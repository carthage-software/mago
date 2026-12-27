use indoc::indoc;
use schemars::JsonSchema;

use mago_allocator::Arena;
use mago_php_version::PHPVersion;
use mago_php_version::PHPVersionRange;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Argument;
use mago_syntax::cst::Call;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_text_edit::Safety;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule::utils::call::function_call_matches_any;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

const UNPIPEABLE_FUNCTIONS: &[&str] = &[
    "array_multisort",
    "array_pop",
    "array_shift",
    "arsort",
    "asort",
    "assert",
    "end",
    "krsort",
    "ksort",
    "natcasesort",
    "natsort",
    "next",
    "prev",
    "reset",
    "rsort",
    "shuffle",
    "sort",
];

const FUNCTIONS_BY_VALUE_POSITION: &[&[&str]] = &[
    &[
        "array_chunk",
        "array_column",
        "array_diff",
        "array_diff_key",
        "array_fill_keys",
        "array_filter",
        "array_intersect",
        "array_intersect_key",
        "array_keys",
        "array_pad",
        "array_reduce",
        "array_reverse",
        "array_slice",
        "array_unique",
        "html_entity_decode",
        "htmlentities",
        "htmlspecialchars",
        "iterator_to_array",
        "json_decode",
        "json_encode",
        "ltrim",
        "mb_convert_case",
        "mb_convert_encoding",
        "mb_str_split",
        "mb_strimwidth",
        "mb_strtolower",
        "mb_strtoupper",
        "mb_substr",
        "number_format",
        "preg_quote",
        "round",
        "rtrim",
        "str_pad",
        "str_repeat",
        "str_split",
        "strip_tags",
        "strstr",
        "strtr",
        "substr",
        "trim",
        "ucwords",
        "wordwrap",
    ],
    &["array_map", "explode", "hash", "implode", "join", "preg_split"],
    &["preg_replace", "preg_replace_callback", "str_ireplace", "str_replace"],
];

const PSL_NAMESPACES: &[&str] = &["Psl\\Dict\\", "Psl\\Iter\\", "Psl\\Str\\", "Psl\\Vec\\"];

const PSL_COMBINING_FUNCTIONS: &[&str] = &[
    "Psl\\Dict\\associate",
    "Psl\\Dict\\merge",
    "Psl\\Str\\concat",
    "Psl\\Str\\format",
    "Psl\\Vec\\concat",
    "Psl\\Vec\\zip",
];

#[derive(Debug, Clone)]
pub struct PreferPipeRule {
    meta: &'static RuleMeta,
    cfg: PreferPipeConfig,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct PreferPipeConfig {
    pub level: Level,
    pub threshold: usize,
}

impl Default for PreferPipeConfig {
    fn default() -> Self {
        Self { level: Level::Help, threshold: 3 }
    }
}

impl Config for PreferPipeConfig {
    fn default_enabled() -> bool {
        false
    }

    fn level(&self) -> Level {
        self.level
    }
}

struct Step<'ast, 'arena> {
    call: &'ast FunctionCall<'arena>,
    value: &'arena Expression<'arena>,
}

impl LintRule for PreferPipeRule {
    type Config = PreferPipeConfig;

    fn meta() -> &'static RuleMeta {
        const META: RuleMeta = RuleMeta {
            name: "Prefer Pipe",
            code: "prefer-pipe",
            description: indoc! {r"
                Detects a value that goes through several nested function calls, and suggests the
                pipe operator (`|>`) instead.

                Nested calls read from the inside out. A pipe lists the same calls in the order
                they run.

                Calls with one argument become `|> trim(...)`, which needs PHP 8.5. Since PHP 8.6,
                calls with more arguments can take part as `|> explode(',', ?)`. The rule only does
                this for PHP and PSL functions where it knows which argument is the value.

                The `threshold` option sets how many nested calls to allow for: a pipe with fewer
                steps is not reported. The default is `3`.

                The fix is potentially unsafe: a function that takes its argument by reference
                cannot be used in a pipe, and the linter cannot see the signature of every function.
            "},
            good_example: indoc! {r"
                <?php

                $slug = $title |> strip_tags(...) |> trim(...) |> strtolower(...);
            "},
            bad_example: indoc! {r"
                <?php

                $slug = strtolower(trim(strip_tags($title)));
            "},
            category: Category::BestPractices,
            requirements: RuleRequirements::PHPVersion(PHPVersionRange::from(PHPVersion::PHP85)),
        };

        &META
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::FunctionCall]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::FunctionCall(outermost) = node else {
            return;
        };

        if !outermost.argument_list.arguments.iter().any(|argument| as_function_call(argument.value()).is_some())
            || is_value_of_outer_step(ctx, outermost)
        {
            return;
        }

        let mut steps = Vec::new();
        let mut next = Some(outermost);
        while let Some(step) = next.and_then(|call| get_step(ctx, call)) {
            next = as_function_call(step.value);
            steps.push(step);
        }

        let Some(innermost) = steps.last() else {
            return;
        };

        if steps.len() < self.cfg.threshold {
            return;
        }

        let source = innermost.value;
        let contents = ctx.source_file.contents.as_ref();
        let pipe = steps
            .iter()
            .rev()
            .map(|step| {
                let name = String::from_utf8_lossy(text(contents, step.call.function.span()));
                let arguments = if step.has_one_argument() { "..." } else { "…" };

                format!("|> {name}({arguments})")
            })
            .collect::<Vec<_>>()
            .join(" ");

        let issue = Issue::new(self.cfg.level, "Use the pipe operator instead of nested calls.")
            .with_code(self.meta.code)
            .with_annotation(
                Annotation::primary(outermost.span())
                    .with_message(format!("A value goes through {} nested calls here", steps.len())),
            )
            .with_annotation(Annotation::secondary(source.span()).with_message("This is the value"))
            .with_note("Nested calls read from the inside out, while a pipe lists them in the order they run.")
            .with_help(format!("Write `… {pipe}`."));

        if steps.iter().any(|step| step.loses_comment(contents)) {
            ctx.collector.report(issue);

            return;
        }

        let wrap_pipe = !can_hold_pipe(ctx, outermost);
        let wrap_source = !can_start_pipe(source);

        ctx.collector.propose(issue, |edits| {
            let opening = match (wrap_pipe, wrap_source) {
                (true, true) => "((",
                (false, false) => "",
                _ => "(",
            };

            edits.push(TextEdit::replace(outermost.start_offset()..source.start_offset(), opening));

            for (index, step) in steps.iter().enumerate().rev() {
                let mut replacement = Vec::new();
                if wrap_source && index + 1 == steps.len() {
                    replacement.push(b')');
                }

                replacement.extend_from_slice(b" |> ");
                let end = if step.has_one_argument() {
                    replacement.extend_from_slice(text(contents, step.call.function.span()));
                    replacement.extend_from_slice(b"(...)");
                    if wrap_pipe && index == 0 {
                        replacement.push(b')');
                    }

                    step.call.end_offset()
                } else {
                    let start = step.call.start_offset() as usize;
                    replacement.extend_from_slice(&contents[start..step.value.start_offset() as usize]);
                    replacement.push(b'?');

                    step.value.end_offset()
                };

                edits.push(TextEdit::replace(step.value.end_offset()..end, replacement));
            }

            if wrap_pipe && !steps[0].has_one_argument() {
                edits.push(TextEdit::insert(outermost.end_offset(), ")"));
            }

            for edit in edits.iter_mut() {
                edit.safety = Safety::PotentiallyUnsafe;
            }
        });
    }
}

impl Step<'_, '_> {
    fn has_one_argument(&self) -> bool {
        self.call.argument_list.arguments.len() == 1
    }

    fn loses_comment(&self, contents: &[u8]) -> bool {
        self.has_one_argument()
            && [
                self.call.function.end_offset()..self.value.start_offset(),
                self.value.end_offset()..self.call.end_offset(),
            ]
            .into_iter()
            .any(|range| {
                contents[range.start as usize..range.end as usize]
                    .iter()
                    .any(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b'(' | b')' | b','))
            })
    }
}

fn text(contents: &[u8], span: Span) -> &[u8] {
    &contents[span.to_range_usize()]
}

fn as_function_call<'arena>(expression: &'arena Expression<'arena>) -> Option<&'arena FunctionCall<'arena>> {
    if let Expression::Call(Call::Function(call)) = expression { Some(call) } else { None }
}

fn get_step<'ast, 'arena, A>(
    ctx: &LintContext<'_, 'arena, A>,
    call: &'ast FunctionCall<'arena>,
) -> Option<Step<'ast, 'arena>>
where
    A: Arena,
{
    let Expression::Identifier(_) = call.function else {
        return None;
    };

    let arguments = &call.argument_list.arguments;
    let position = match arguments.len() {
        0 => return None,
        1 if function_call_matches_any(ctx, call, UNPIPEABLE_FUNCTIONS).is_some() => return None,
        1 => 0,
        _ => {
            let is_unpacked = |argument: &Argument<'_>| matches!(argument, Argument::Positional(argument) if argument.ellipsis.is_some());
            if !ctx.php_version.is_supported(Feature::PartialFunctionApplication) || arguments.iter().any(is_unpacked) {
                return None;
            }

            get_value_position(ctx, call)?
        }
    };

    match arguments.get(position)? {
        Argument::Positional(argument) if argument.ellipsis.is_none() && !is_literal(argument.value) => {
            Some(Step { call, value: argument.value })
        }
        _ => None,
    }
}

fn is_literal(expression: &Expression<'_>) -> bool {
    match expression.unparenthesized() {
        Expression::Literal(_) => true,
        Expression::Binary(binary) => is_literal(binary.lhs) && is_literal(binary.rhs),
        _ => false,
    }
}

fn get_value_position<'arena, A>(ctx: &LintContext<'_, 'arena, A>, call: &FunctionCall<'arena>) -> Option<usize>
where
    A: Arena,
{
    let name = ctx.lookup_name(call.function);
    let is_psl = PSL_NAMESPACES.iter().any(|namespace| {
        name.get(..namespace.len()).is_some_and(|prefix| prefix.eq_ignore_ascii_case(namespace.as_bytes()))
    });

    if is_psl {
        return PSL_COMBINING_FUNCTIONS
            .iter()
            .all(|function| !name.eq_ignore_ascii_case(function.as_bytes()))
            .then_some(0);
    }

    FUNCTIONS_BY_VALUE_POSITION.iter().position(|functions| function_call_matches_any(ctx, call, functions).is_some())
}

fn is_value_of_outer_step<'arena, A>(ctx: &LintContext<'_, 'arena, A>, call: &FunctionCall<'arena>) -> bool
where
    A: Arena,
{
    let (Some(Node::PositionalArgument(_)), Some(Node::FunctionCall(outer))) =
        (ctx.get_nth_parent(2), ctx.get_nth_parent(5))
    else {
        return false;
    };

    get_step(ctx, outer).is_some_and(|step| step.value.span() == call.span())
}

fn can_hold_pipe<'arena, A>(ctx: &LintContext<'_, 'arena, A>, call: &FunctionCall<'arena>) -> bool
where
    A: Arena,
{
    match ctx.get_nth_parent(2) {
        Some(Node::Pipe(pipe)) => pipe.input.span() == call.span(),
        Some(
            Node::ArrowFunction(_)
            | Node::Assignment(_)
            | Node::Echo(_)
            | Node::EchoTag(_)
            | Node::ExpressionStatement(_)
            | Node::Foreach(_)
            | Node::If(_)
            | Node::KeyValueArrayElement(_)
            | Node::MatchDefaultArm(_)
            | Node::MatchExpressionArm(_)
            | Node::NamedArgument(_)
            | Node::Parenthesized(_)
            | Node::PositionalArgument(_)
            | Node::Return(_)
            | Node::ValueArrayElement(_)
            | Node::While(_),
        ) => true,
        _ => false,
    }
}

fn can_start_pipe(expression: &Expression<'_>) -> bool {
    matches!(
        expression,
        Expression::Access(_)
            | Expression::Array(_)
            | Expression::ArrayAccess(_)
            | Expression::Call(_)
            | Expression::CompositeString(_)
            | Expression::ConstantAccess(_)
            | Expression::Instantiation(_)
            | Expression::LegacyArray(_)
            | Expression::Literal(_)
            | Expression::MagicConstant(_)
            | Expression::Parenthesized(_)
            | Expression::Pipe(_)
            | Expression::Variable(_)
    )
}

#[cfg(test)]
mod tests {
    use indoc::indoc;
    use mago_php_version::PHPVersion;
    use mago_text_edit::Safety;

    use super::PreferPipeRule;
    use crate::rule::tests::collect_issues;
    use crate::settings::Settings;
    use crate::test_lint_failure;
    use crate::test_lint_fix;
    use crate::test_lint_success;

    fn php85(settings: &mut Settings) {
        settings.php_version = PHPVersion::PHP85;
    }

    fn php86(settings: &mut Settings) {
        settings.php_version = PHPVersion::PHP86;
    }

    test_lint_success! {
        name = calls_that_do_not_fit_a_pipe,
        rule = PreferPipeRule,
        settings = php85,
        code = indoc! {r"
            <?php

            count(array_filter($a));
            trim(strtolower($a));
            trim(strtolower(make($a, $b)));
            trim(strtolower(...ltrim($a)));
            trim(strtolower(ltrim('a')));
            trim(strtolower(ltrim(('a' . 'b'))));
            trim(string: strtolower(ltrim($a)));
            sort(array_values(array_filter($a)));
            \end(array_values(array_filter($a)));
            implode(', ', array_map($f, array_filter($a)));
            $f($g($h($a)));
            $a |> ltrim(...) |> strtolower(...) |> trim(...);
        "}
    }

    test_lint_success! {
        name = value_position_is_unknown_or_unclear,
        rule = PreferPipeRule,
        settings = php86,
        code = indoc! {r"
            <?php

            use Psl\Vec;

            make(build(create($a, 1), 2), 3);
            Vec\concat(Vec\concat(Vec\concat($a, $b), $c), $d);
            array_merge(array_merge(array_merge($a, $b), $c), $d);
            implode(trim(strtolower($a)), $b);
            array_slice(array_slice(array_slice($a, ...$b), 1), 1);
        "}
    }

    test_lint_failure! {
        name = one_report_per_chain,
        rule = PreferPipeRule,
        count = 2,
        settings = php85,
        code = indoc! {r"
            <?php

            a(b(c(d(e($a)))));
            make(1, a(b(c($a))));
        "}
    }

    test_lint_failure! {
        name = threshold_is_the_number_of_steps,
        rule = PreferPipeRule,
        count = 1,
        settings = |settings: &mut Settings| {
            settings.php_version = PHPVersion::PHP85;
            settings.rules.prefer_pipe.config.threshold = 2;
        },
        code = "<?php count(array_filter($a));"
    }

    test_lint_fix! {
        name = fix_calls_with_one_argument,
        rule = PreferPipeRule,
        settings = php85,
        code = indoc! {r"
            <?php

            $a = strtolower(trim(strip_tags($title)));
            return trim(\App\clean(strtolower(make($a, $b)),));
            $f = fn($a) => trim(strtolower(ltrim($a->b['c'])));
            $a = trim(strtolower(ltrim($b ?? 'c')));
            $a = 'x' . trim(strtolower(ltrim($b)));
            $a = trim(strtolower(ltrim($b . 'c'))) === 'd';
            $a = trim(strtolower(ltrim($b)))[0];
            $a = trim(strtolower(ltrim($b))) |> ucfirst(...);
            $a = end(trim(strtolower(ltrim($b))));
            $a = trim(strtolower(ltrim(make('a'))));
        "},
        fixed = indoc! {r"
            <?php

            $a = $title |> strip_tags(...) |> trim(...) |> strtolower(...);
            return make($a, $b) |> strtolower(...) |> \App\clean(...) |> trim(...);
            $f = fn($a) => $a->b['c'] |> ltrim(...) |> strtolower(...) |> trim(...);
            $a = ($b ?? 'c') |> ltrim(...) |> strtolower(...) |> trim(...);
            $a = 'x' . ($b |> ltrim(...) |> strtolower(...) |> trim(...));
            $a = (($b . 'c') |> ltrim(...) |> strtolower(...) |> trim(...)) === 'd';
            $a = ($b |> ltrim(...) |> strtolower(...) |> trim(...))[0];
            $a = $b |> ltrim(...) |> strtolower(...) |> trim(...) |> ucfirst(...);
            $a = end($b |> ltrim(...) |> strtolower(...) |> trim(...));
            $a = make('a') |> ltrim(...) |> strtolower(...) |> trim(...);
        "}
    }

    test_lint_fix! {
        name = fix_calls_with_several_arguments,
        rule = PreferPipeRule,
        settings = php86,
        code = indoc! {r"
            <?php

            namespace App;

            use Psl\Str;
            use Psl\Vec;

            $a = implode(', ', array_map(trim(...), explode(',', $b)));
            $a = Vec\filter(Vec\map(Vec\keys($b), fn($c) => $c + 1), $d);
            $a = 'x' . Str\join(Vec\map(Vec\keys($b), $c), ', ');
            $a = array_values(array_slice(array_filter($b), 1, preserve_keys: true));
            $a = \str_replace('a', 'b', \trim(\strtolower($b)));
        "},
        fixed = indoc! {r"
            <?php

            namespace App;

            use Psl\Str;
            use Psl\Vec;

            $a = $b |> explode(',', ?) |> array_map(trim(...), ?) |> implode(', ', ?);
            $a = $b |> Vec\keys(...) |> Vec\map(?, fn($c) => $c + 1) |> Vec\filter(?, $d);
            $a = 'x' . ($b |> Vec\keys(...) |> Vec\map(?, $c) |> Str\join(?, ', '));
            $a = $b |> array_filter(...) |> array_slice(?, 1, preserve_keys: true) |> array_values(...);
            $a = $b |> \strtolower(...) |> \trim(...) |> \str_replace('a', 'b', ?);
        "}
    }

    #[test]
    fn fix_is_potentially_unsafe_and_keeps_comments() {
        let issues = collect_issues::<PreferPipeRule, _>(
            indoc! {r"
                <?php

                trim(strtolower(ltrim($a)));
                trim(strtolower(ltrim($a /* why */)));
            "},
            None,
            Some(php85),
        );

        let edits: Vec<_> = issues.iter().map(|issue| issue.edits.values().flatten().collect::<Vec<_>>()).collect();
        assert_eq!(edits.len(), 2);
        assert!(!edits[0].is_empty());
        assert!(edits[0].iter().all(|edit| edit.safety == Safety::PotentiallyUnsafe));
        assert!(edits[1].is_empty());
    }
}
