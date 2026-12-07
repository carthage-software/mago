use indoc::indoc;
use mago_allocator::Arena;
use schemars::JsonSchema;

use mago_database::file::File;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::MethodBody;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::lexer::Lexer;
use mago_syntax::settings::LexerSettings;
use mago_syntax_core::input::Input;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

const DEFAULT_THRESHOLD: u32 = 100;

#[derive(Debug, Clone)]
pub struct ExcessiveMethodLengthRule {
    meta: &'static RuleMeta,
    cfg: ExcessiveMethodLengthConfig,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct ExcessiveMethodLengthConfig {
    pub level: Level,
    pub threshold: u32,
    /// Count only lines that contain code, ignoring blank lines and comment-only lines.
    ///
    /// Default: `false` (every line from the declaration to the closing brace is counted).
    pub count_only_code_lines: bool,
}

impl Default for ExcessiveMethodLengthConfig {
    fn default() -> Self {
        Self { level: Level::Warning, threshold: DEFAULT_THRESHOLD, count_only_code_lines: false }
    }
}

impl Config for ExcessiveMethodLengthConfig {
    fn level(&self) -> Level {
        self.level
    }
}

impl LintRule for ExcessiveMethodLengthRule {
    type Config = ExcessiveMethodLengthConfig;

    fn meta() -> &'static RuleMeta {
        const META: RuleMeta = RuleMeta {
            name: "Excessive Method Length",
            code: "excessive-method-length",
            description: indoc! {r"
                Detects functions and methods that span more lines than a configurable threshold.
            "},
            good_example: indoc! {r"
                <?php

                function greet(string $name): string {
                    return 'Hello, ' . $name;
                }
            "},
            bad_example: indoc! {r"
                <?php

                function process(array $items): int {
                    $total = 0;
                    $total += $items[0];
                    $total += $items[1];
                    $total += $items[2];
                    $total += $items[3];
                    $total += $items[4];
                    $total += $items[5];
                    $total += $items[6];
                    $total += $items[7];
                    $total += $items[8];
                    $total += $items[9];
                    $total += $items[10];
                    $total += $items[11];
                    $total += $items[12];
                    $total += $items[13];
                    $total += $items[14];
                    $total += $items[15];
                    $total += $items[16];
                    $total += $items[17];
                    $total += $items[18];
                    $total += $items[19];
                    $total += $items[20];
                    $total += $items[21];
                    $total += $items[22];
                    $total += $items[23];
                    $total += $items[24];
                    $total += $items[25];
                    $total += $items[26];
                    $total += $items[27];
                    $total += $items[28];
                    $total += $items[29];
                    $total += $items[30];
                    $total += $items[31];
                    $total += $items[32];
                    $total += $items[33];
                    $total += $items[34];
                    $total += $items[35];
                    $total += $items[36];
                    $total += $items[37];
                    $total += $items[38];
                    $total += $items[39];
                    $total += $items[40];
                    $total += $items[41];
                    $total += $items[42];
                    $total += $items[43];
                    $total += $items[44];
                    $total += $items[45];
                    $total += $items[46];
                    $total += $items[47];
                    $total += $items[48];
                    $total += $items[49];
                    $total += $items[50];
                    $total += $items[51];
                    $total += $items[52];
                    $total += $items[53];
                    $total += $items[54];
                    $total += $items[55];
                    $total += $items[56];
                    $total += $items[57];
                    $total += $items[58];
                    $total += $items[59];
                    $total += $items[60];
                    $total += $items[61];
                    $total += $items[62];
                    $total += $items[63];
                    $total += $items[64];
                    $total += $items[65];
                    $total += $items[66];
                    $total += $items[67];
                    $total += $items[68];
                    $total += $items[69];
                    $total += $items[70];
                    $total += $items[71];
                    $total += $items[72];
                    $total += $items[73];
                    $total += $items[74];
                    $total += $items[75];
                    $total += $items[76];
                    $total += $items[77];
                    $total += $items[78];
                    $total += $items[79];
                    $total += $items[80];
                    $total += $items[81];
                    $total += $items[82];
                    $total += $items[83];
                    $total += $items[84];
                    $total += $items[85];
                    $total += $items[86];
                    $total += $items[87];
                    $total += $items[88];
                    $total += $items[89];
                    $total += $items[90];
                    $total += $items[91];
                    $total += $items[92];
                    $total += $items[93];
                    $total += $items[94];
                    $total += $items[95];
                    $total += $items[96];
                    $total += $items[97];
                    $total += $items[98];
                    $total += $items[99];

                    return $total;
                }
            "},
            category: Category::Maintainability,
            requirements: RuleRequirements::None,
        };

        &META
    }

    fn targets() -> &'static [NodeKind] {
        const TARGETS: &[NodeKind] = &[NodeKind::Method, NodeKind::Function];

        TARGETS
    }

    fn build(settings: &RuleSettings<ExcessiveMethodLengthConfig>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let (kind, start, end) = match node {
            Node::Function(function) => {
                ("Function", function.function.span().start.offset, function.body.span().end.offset)
            }
            Node::Method(method) => {
                let MethodBody::Concrete(body) = &method.body else {
                    return;
                };

                let start = method.modifiers.first().map_or(method.function.span(), HasSpan::span).start.offset;

                ("Method", start, body.span().end.offset)
            }
            _ => return,
        };

        let lines = if self.cfg.count_only_code_lines { count_code_lines(ctx.source_file, start, end) } else { None }
            .unwrap_or_else(|| ctx.source_file.line_number(end) - ctx.source_file.line_number(start) + 1);

        if lines <= self.cfg.threshold {
            return;
        }

        let issue = Issue::new(self.cfg.level, format!("{kind} is too long."))
            .with_code(self.meta.code)
            .with_annotation(Annotation::primary(node.span()).with_message(format!(
                "This {} spans {lines} lines, which exceeds the threshold of {}.",
                kind.to_ascii_lowercase(),
                self.cfg.threshold
            )))
            .with_note("Long functions and methods are harder to read, test, and maintain.")
            .with_help("Extract cohesive parts into smaller functions or methods.");

        ctx.collector.report(issue);
    }
}

fn count_code_lines(file: &File, start: u32, end: u32) -> Option<u32> {
    let source = &file.contents[start as usize..end as usize];
    let mut lexer = Lexer::scripting(Input::new(file.id, source), LexerSettings { enable_short_tags: false });
    let mut last_counted: Option<u32> = None;
    let mut count = 0;

    while let Some(token) = lexer.advance() {
        let token = token.ok()?;
        if token.kind.is_trivia() {
            continue;
        }

        let token_start = start + token.start.offset;
        let first = file.line_number(token_start);
        let last = file.line_number(token_start + (token.value.len() as u32).saturating_sub(1));
        let from = last_counted.map_or(first, |counted| first.max(counted + 1));

        count += (last + 1).saturating_sub(from);
        last_counted = Some(last);
    }

    Some(count)
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::ExcessiveMethodLengthRule;
    use crate::test_lint_failure;
    use crate::test_lint_success;

    test_lint_success! {
        name = method_at_threshold,
        rule = ExcessiveMethodLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            class A {
                public function a() {
                    return 1;
                }
            }
        "}
    }

    test_lint_failure! {
        name = method_one_over_threshold,
        rule = ExcessiveMethodLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            class A {
                public function a() {
                    $x = 1;
                    return $x;
                }
            }
        "}
    }

    test_lint_failure! {
        name = function_over_threshold,
        rule = ExcessiveMethodLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            function a() {
                $x = 1;
                return $x;
            }
        "}
    }

    test_lint_failure! {
        name = blank_and_comment_lines_count,
        rule = ExcessiveMethodLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            function a() {

                // note
                return 1;
            }
        "}
    }

    test_lint_success! {
        name = attributes_are_not_counted,
        rule = ExcessiveMethodLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            #[Attr]
            function a() {
                return 1;
            }
        "}
    }

    test_lint_success! {
        name = docblock_is_not_counted,
        rule = ExcessiveMethodLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            /**
             * Docs.
             */
            function a() {
                return 1;
            }
        "}
    }

    test_lint_failure! {
        name = anonymous_class_method_over_threshold,
        rule = ExcessiveMethodLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            $o = new class {
                public function a() {
                    $x = 1;
                    return $x;
                }
            };
        "}
    }

    test_lint_success! {
        name = abstract_method_is_ignored,
        rule = ExcessiveMethodLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 0;
        },
        code = indoc! {r"
            <?php

            abstract class A {
                abstract public function a();
            }
        "}
    }

    test_lint_success! {
        name = closures_are_not_checked,
        rule = ExcessiveMethodLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
        },
        code = indoc! {r"
            <?php

            $f = function () {
                $x = 1;
                return $x;
            };
        "}
    }

    test_lint_success! {
        name = code_only_ignores_blank_and_comment_lines,
        rule = ExcessiveMethodLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
            s.rules.excessive_method_length.config.count_only_code_lines = true;
        },
        code = indoc! {r"
            <?php

            function a() {

                // note
                return 1;
            }
        "}
    }

    test_lint_success! {
        name = code_only_ignores_multiline_comments,
        rule = ExcessiveMethodLengthRule,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
            s.rules.excessive_method_length.config.count_only_code_lines = true;
        },
        code = indoc! {r"
            <?php

            function a() {
                /*
                 * a
                 * b
                 */
                return 1;
            }
        "}
    }

    test_lint_failure! {
        name = code_only_counts_lines_with_trailing_comment,
        rule = ExcessiveMethodLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
            s.rules.excessive_method_length.config.count_only_code_lines = true;
        },
        code = indoc! {r"
            <?php

            function a() {
                $x = 1; // trailing
                return $x;
            }
        "}
    }

    test_lint_failure! {
        name = code_only_counts_every_line_of_multiline_statement,
        rule = ExcessiveMethodLengthRule,
        count = 1,
        settings = |s: &mut crate::settings::Settings| {
            s.rules.excessive_method_length.config.threshold = 3;
            s.rules.excessive_method_length.config.count_only_code_lines = true;
        },
        code = indoc! {r"
            <?php

            function a() {
                return [
                    1,
                ];
            }
        "}
    }
}
