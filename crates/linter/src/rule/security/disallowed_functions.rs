use indoc::indoc;
use mago_allocator::Arena;
use schemars::JsonSchema;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule::utils::call::function_call_matches;
use crate::rule::utils::consts::EXTENSION_FUNCTIONS;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct DisallowedFunctionsRule {
    meta: &'static RuleMeta,
    cfg: DisallowedFunctionsConfig,
}

/// An entry that can be either a simple string or an object with name and optional help and level override.
#[derive(Debug, Clone, Eq, PartialEq, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
pub enum DisallowedEntry {
    /// Simple string entry (just the name).
    Simple(String),
    /// Entry with name and optional help message and level override.
    Advanced {
        name: String,
        #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
        help: Option<String>,
        /// Optional level that supersedes the top-level config level for this entry.
        #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
        level: Option<Level>,
    },
}

impl DisallowedEntry {
    /// Returns the name of the disallowed item.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            DisallowedEntry::Simple(name) => name,
            DisallowedEntry::Advanced { name, .. } => name,
        }
    }

    /// Returns the custom help message, if any.
    #[must_use]
    pub fn help(&self) -> Option<&str> {
        match self {
            DisallowedEntry::Simple(_) => None,
            DisallowedEntry::Advanced { help, .. } => help.as_deref(),
        }
    }

    /// Returns the entry-specific level, if any, which supersedes the top-level config level.
    #[must_use]
    pub fn level(&self) -> Option<Level> {
        match self {
            DisallowedEntry::Simple(_) => None,
            DisallowedEntry::Advanced { level, .. } => *level,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct DisallowedFunctionsConfig {
    pub level: Level,
    #[cfg_attr(feature = "serde", serde(default))]
    pub functions: Vec<DisallowedEntry>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub extensions: Vec<DisallowedEntry>,
}

impl Default for DisallowedFunctionsConfig {
    fn default() -> Self {
        Self { level: Level::Warning, functions: Vec::new(), extensions: Vec::new() }
    }
}

impl Config for DisallowedFunctionsConfig {
    fn level(&self) -> Level {
        self.level
    }
}

impl LintRule for DisallowedFunctionsRule {
    type Config = DisallowedFunctionsConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "Disallowed Functions",
            code: "disallowed-functions",
            description: indoc! {r"
                Flags calls to functions that are disallowed via rule configuration.

                You can specify which functions or extensions should be disallowed through the
                `functions` or `extensions` options. This helps enforce coding standards,
                security restrictions, or the usage of preferred alternatives.

                The language constructs `exit`, `die`, `print` and `eval` can be listed in `functions`
                too. `exit` and `die` are separate entries: list both to disallow both.

                Each entry can be a simple string or an object with `name`, an optional `help`,
                and an optional `level` that supersedes the top-level `level` for that entry:

                ```toml
                functions = [
                    'eval',
                    { name = 'error_log', help = 'Use MyLogger instead.' },
                    { name = 'var_dump', level = 'error' },
                    { name = 'var_dump', help = 'Do not commit debug code.', level = 'error' },
                ]
                ```
            "},
            good_example: indoc! {r"
                <?php

                function allowed_function(): void {
                    // ...
                }

                allowed_function(); // Not flagged
            "},
            bad_example: indoc! {r"
                <?php

                curl_init(); // Error: part of a disallowed extension
            "},
            category: Category::Security,

            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[
            NodeKind::FunctionCall,
            NodeKind::ExitConstruct,
            NodeKind::DieConstruct,
            NodeKind::PrintConstruct,
            NodeKind::EvalConstruct,
        ]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config.clone() }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        // Check explicit disallowed functions
        for entry in &self.cfg.functions {
            let function_name = entry.name();
            let is_match = match node {
                Node::FunctionCall(function_call) => function_call_matches(ctx, function_call, function_name),
                Node::ExitConstruct(_) => function_name.eq_ignore_ascii_case("exit"),
                Node::DieConstruct(_) => function_name.eq_ignore_ascii_case("die"),
                Node::PrintConstruct(_) => function_name.eq_ignore_ascii_case("print"),
                Node::EvalConstruct(_) => function_name.eq_ignore_ascii_case("eval"),
                _ => false,
            };

            if !is_match {
                continue;
            }

            let help_text = entry.help().unwrap_or(
                "Use an alternative function or update your configuration if this restriction is no longer needed.",
            );

            let level = entry.level().unwrap_or(self.cfg.level);

            let issue = Issue::new(level, format!("Function `{function_name}` is disallowed."))
                .with_code(self.meta.code)
                .with_annotation(
                    Annotation::primary(node.span())
                        .with_message(format!("call to disallowed function `{function_name}`")),
                )
                .with_note(format!(
                    "The function `{function_name}` is explicitly disallowed by your project configuration."
                ))
                .with_help(help_text.to_owned());

            ctx.collector.report(issue);

            return;
        }

        let Node::FunctionCall(function_call) = node else {
            return;
        };

        // Check disallowed extensions
        for (extension, functions) in &EXTENSION_FUNCTIONS {
            let Some(entry) = self.cfg.extensions.iter().find(|e| e.name().eq_ignore_ascii_case(extension)) else {
                continue;
            };

            let help_text = entry
                .help()
                .unwrap_or("Avoid using this extension or update your configuration if exceptions are acceptable.");

            let level = entry.level().unwrap_or(self.cfg.level);

            for function_name in *functions {
                if !function_call_matches(ctx, function_call, function_name) {
                    continue;
                }

                ctx.collector.report(
                    Issue::new(
                        level,
                        format!("Function `{function_name}` from the `{extension}` extension is disallowed."),
                    )
                    .with_code(self.meta.code)
                    .with_annotation(Annotation::primary(function_call.span()).with_message(format!(
                        "call to `{function_name}`, which belongs to the disallowed `{extension}` extension"
                    )))
                    .with_note(format!(
                        "All functions from the `{extension}` extension are disallowed by your project configuration."
                    ))
                    .with_help(help_text.to_owned()),
                );

                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::*;
    use crate::test_lint_failure;
    use crate::test_lint_success;

    test_lint_failure! {
        name = issue_3262,
        rule = DisallowedFunctionsRule,
        count = 7,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.disallowed_functions.config.functions =
                ["exit", "Die", "print", "eval"].map(|name| DisallowedEntry::Simple(name.to_string())).to_vec();
        },
        code = indoc! {r"
            <?php

            namespace App;

            print 'x';
            eval('1;');
            \exit(1);
            EXIT(1);
            $ready or die;
            $ready or die('x');
            exit;
        "}
    }

    test_lint_success! {
        name = issue_3262_exit_does_not_cover_die,
        rule = DisallowedFunctionsRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.disallowed_functions.config.functions = vec![DisallowedEntry::Simple("exit".to_string())];
            s.rules.disallowed_functions.config.extensions = vec![DisallowedEntry::Simple("curl".to_string())];
        },
        code = indoc! {r"
            <?php

            print 'x';
            die('x');
        "}
    }
}
