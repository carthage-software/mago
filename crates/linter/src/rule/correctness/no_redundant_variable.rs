use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule::utils::variable_usage;
use crate::rule::utils::variable_usage::RedundantRecorder;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct NoRedundantVariableRule {
    meta: &'static RuleMeta,
    cfg: NoRedundantVariableConfig,
}

level_config!(NoRedundantVariableConfig, Level::Warning, disabled);

impl LintRule for NoRedundantVariableRule {
    type Config = NoRedundantVariableConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Redundant Variable",
            code: "no-redundant-variable",
            description: indoc! {"
                Flags variables that are written or declared but whose value is never read.

                Detects fully-unused variables (assigned and never referenced) as well as
                variables whose only mention is on the write side — for example, an
                undefined name passed to a function as a potential by-reference output where
                the result is never observed by the caller.

                Variables whose name starts with an underscore (`$_`, `$_foo`) are treated as
                intentionally-discarded and are ignored. Variables declared via `global` or
                `static` are also ignored, since they are bindings to external scope.

                The rule analyses one function-like scope at a time. It bails out of any scope
                that uses variable variables (`$$x`, `${expr}`) or calls `extract()`, since
                those introduce names the linter cannot resolve.
            "},
            good_example: indoc! {r#"
                <?php

                function greet(string $name): string
                {
                    $greeting = "Hello, $name!";

                    return $greeting;
                }
            "#},
            bad_example: indoc! {r#"
                <?php

                function greet(string $name): string
                {
                    $unused = compute_something();

                    return "Hello, $name!";
                }
            "#},
            category: Category::Correctness,
            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::Function, NodeKind::Method, NodeKind::Closure]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Some(parts) = variable_usage::function_like_parts(node) else {
            return;
        };

        let usage: RedundantRecorder<'_> =
            variable_usage::analyze(parts.parameter_list, parts.body, parts.use_clause, parts.binds_this);
        if usage.bailed {
            return;
        }

        for (name, info) in &usage.info {
            if info.do_not_flag {
                continue;
            }

            if variable_usage::is_silenced_name(name) {
                continue;
            }

            let Some(span) = info.pending_write else {
                continue;
            };

            let bare = name.trim_prefix(b"$");
            let name_display = mago_bytes::BytesDisplay(name);
            let bare_display = mago_bytes::BytesDisplay(bare);
            ctx.collector.report(
                Issue::new(self.cfg.level(), format!("Variable `{name_display}` is assigned but never used."))
                    .with_code(self.meta.code)
                    .with_annotation(
                        Annotation::primary(span)
                            .with_message(format!("`{name_display}` is written here but its value is never observed")),
                    )
                    .with_note(
                        "If this is intentional (e.g. a discarded by-reference output), rename to `$_` or `$_<name>`.",
                    )
                    .with_help(format!(
                        "Remove the assignment, or rename the variable to `$_{bare_display}` to silence this rule."
                    )),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::NoRedundantVariableRule;
    use crate::test_lint_failure;
    use crate::test_lint_success;

    test_lint_failure! {
        name = simple_unused_variable,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                $a = 1;
                return;
            }
        "#}
    }

    test_lint_failure! {
        name = unused_assignment_with_side_effect_rhs,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                $name = compute_something();
                return 'world';
            }
        "#}
    }

    test_lint_failure! {
        name = potential_by_ref_assignment_unused,
        rule = NoRedundantVariableRule,
        count = 2,
        code = indoc! {r#"
            <?php

            function f() {
                $a = bar($y);
            }
        "#}
    }

    test_lint_success! {
        name = used_variable_is_fine,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(string $name) {
                $greeting = "Hello, $name!";
                return $greeting;
            }
        "#}
    }

    test_lint_success! {
        name = underscore_prefix_silenced,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                $_ = compute();
                $_ignored = compute2();
            }
        "#}
    }

    test_lint_success! {
        name = global_declaration_kept,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                global $config;
            }
        "#}
    }

    test_lint_success! {
        name = static_declaration_kept,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function next_id(): int {
                static $counter = 0;
                $counter++;
                return $counter;
            }
        "#}
    }

    test_lint_success! {
        name = compact_marks_named_locals_as_used,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                $name = 'world';
                $age = 42;
                return compact('name', 'age');
            }
        "#}
    }

    test_lint_success! {
        name = compact_marks_names_from_arrays_and_expressions_as_used,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function in_an_array() {
                $a = 1;
                $b = 2;
                return compact(['a', ['b']]);
            }

            function any_name(string $name) {
                $a = 1;
                return compact($name);
            }

            function one_of_two(bool $first) {
                $a = 1;
                $b = 2;
                return compact('a', $first ? 'a' : 'b');
            }

            function unpacked(array $names) {
                $a = 1;
                return compact(...$names);
            }
        "#}
    }

    test_lint_failure! {
        name = compact_array_marks_only_its_names_as_used,
        rule = NoRedundantVariableRule,
        count = 1,
        code = indoc! {r#"
            <?php

            function f() {
                $a = 1;
                $b = 2;
                return compact(['a']);
            }
        "#}
    }

    test_lint_success! {
        name = extract_bails_function,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(array $data) {
                $local = 1;
                extract($data);
                return $local;
            }
        "#}
    }

    test_lint_success! {
        name = variable_variable_bails_function,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                $name = 'foo';
                $$name = 1;
                return null;
            }
        "#}
    }

    test_lint_success! {
        name = if_else_branches_share_scope,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(bool $cond) {
                if ($cond) {
                    $msg = 'yes';
                } else {
                    $msg = 'no';
                }
                return $msg;
            }
        "#}
    }

    test_lint_success! {
        name = closure_use_clause_captures_outer,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                $base = 10;
                $add = function (int $x) use ($base) {
                    return $x + $base;
                };
                return $add(5);
            }
        "#}
    }

    test_lint_success! {
        name = arrow_fn_captures_outer_variable,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                $base = 10;
                $add = fn(int $x) => $x + $base;
                return $add(5);
            }
        "#}
    }

    test_lint_success! {
        name = anonymous_class_constructor_argument_counts_as_use,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            declare(strict_types=1);

            namespace Foo;

            function baz(array $options = []): object
            {
                $name = \uniqid("name-");

                return new class($name) {
                    public function __construct(private string $name)
                    {
                    }

                    public function getName(): string
                    {
                        return \sprintf("Hello %s!", $this->name);
                    }
                };
            }
        "#}
    }

    test_lint_failure! {
        name = catch_variable_unused,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                try {
                    return run();
                } catch (Throwable $e) {
                    return null;
                }
            }
        "#}
    }

    test_lint_failure! {
        name = foreach_value_unused,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(array $items) {
                $count = 0;
                foreach ($items as $item) {
                    $count++;
                }
                return $count;
            }
        "#}
    }

    test_lint_success! {
        name = unset_counts_as_use,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f() {
                $tmp = compute();
                unset($tmp);
            }
        "#}
    }

    test_lint_success! {
        name = foreach_loop_wraparound_read,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(array $items): void {
                $shown = false;
                foreach ($items as $item) {
                    if (!$shown) {
                        echo "header\n";
                        $shown = true;
                    }
                    echo $item, "\n";
                }
            }
        "#}
    }

    test_lint_success! {
        name = while_loop_wraparound_read,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(): void {
                $i = 0;
                $seen = false;
                while ($i < 10) {
                    if (!$seen) {
                        echo "first\n";
                        $seen = true;
                    }
                    $i++;
                }
            }
        "#}
    }

    test_lint_success! {
        name = do_while_loop_wraparound_read,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(): void {
                $seen = false;
                do {
                    if (!$seen) {
                        echo "first\n";
                        $seen = true;
                    }
                } while (random_int(0, 1));
            }
        "#}
    }

    test_lint_success! {
        name = for_loop_wraparound_read,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(): void {
                $seen = false;
                for ($i = 0; $i < 10; $i++) {
                    if (!$seen) {
                        echo "first\n";
                        $seen = true;
                    }
                }
            }
        "#}
    }

    test_lint_failure! {
        name = unused_variable_inside_loop,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(array $items): void {
                foreach ($items as $item) {
                    $unused = 1;
                    echo $item, "\n";
                }
            }
        "#}
    }

    test_lint_failure! {
        name = body_writes_only_value_never_read,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(array $items): void {
                foreach ($items as $item) {
                    $tmp = compute();
                    echo $item;
                }
            }
        "#}
    }

    test_lint_success! {
        name = nested_loop_running_totals_observed_on_next_iteration,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            /**
             * @param array<string, array<int, int>> $uploads
             */
            function tally(array $uploads, int $left_files, int $left_bytes): void {
                $files = 0;
                $bytes = 0;

                foreach ($uploads as $list) {
                    foreach ($list as $size) {
                        if ($files >= $left_files) {
                            continue;
                        }
                        $b = (int) $size;
                        if (($b + $bytes) > $left_bytes) {
                            continue;
                        }
                        ++$files;
                        $bytes += $b;
                    }
                }
            }
        "#}
    }

    test_lint_failure! {
        name = unused_variable_in_32_nested_loops,
        rule = NoRedundantVariableRule,
        code = indoc! {r"
            <?php

            function drain(int $n): void
            {
                while ($n > 0) while ($n > 0) while ($n > 0) while ($n > 0)
                while ($n > 0) while ($n > 0) while ($n > 0) while ($n > 0)
                while ($n > 0) while ($n > 0) while ($n > 0) while ($n > 0)
                while ($n > 0) while ($n > 0) while ($n > 0) while ($n > 0)
                while ($n > 0) while ($n > 0) while ($n > 0) while ($n > 0)
                while ($n > 0) while ($n > 0) while ($n > 0) while ($n > 0)
                while ($n > 0) while ($n > 0) while ($n > 0) while ($n > 0)
                while ($n > 0) while ($n > 0) while ($n > 0) while ($n > 0)
                {
                    $unused = $n--;
                }
            }
        "}
    }

    test_lint_success! {
        name = for_loop_condition_observes_body_write_on_wraparound,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            /** @param array<int> $par */
            function test(array &$par): void
            {
                $cnt = count($par);

                for ($i = 0; $i < $cnt; $i++) {
                    if (0 == mt_rand(0, 10)) {
                        $par[] = mt_rand(100, 200);
                        $cnt = count($par);
                    }
                }
            }
        "#}
    }

    test_lint_success! {
        name = while_loop_condition_observes_body_write_on_wraparound,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(): void {
                $items = [];
                $count = 0;
                while ($count < 10) {
                    $items[] = $count;
                    $count = count($items);
                }
            }
        "#}
    }

    test_lint_success! {
        name = passing_this_as_argument_is_not_flagged,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            namespace App;

            use SplObjectStorage;

            final class Foo {
                public function bar(SplObjectStorage $storage): void {
                    $storage->attach($this);
                }
            }
        "#}
    }

    test_lint_success! {
        name = this_passed_in_non_static_closure,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            class C {
                public function go(): void {
                    $fn = function () { return get_class($this); };
                    $fn();
                }
            }
        "#}
    }

    test_lint_success! {
        name = closure_by_ref_capture_does_not_flag_outer_assignment,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function test(array &$par): void {
                $todo = [42 => [1 => 0]];

                $rec = function (int $parent) use (&$todo): array {
                    $out = [];
                    if (isset($todo[$parent])) {
                        foreach ($todo[$parent] as $e => $_dummy) {
                            $out[$e] = $e;
                        }
                    }
                    return $out;
                };

                $par['struct'] = $rec(123);
            }
        "#}
    }

    test_lint_success! {
        name = write_read_through_by_ref_capture_is_used,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function f(): void {
                $previous = null;

                $previous = set_error_handler(static function () use (&$previous): bool {
                    return is_callable($previous) && (bool) $previous(...func_get_args());
                });
            }

            function g(): int {
                $n = 0;
                $c = function () use (&$n): int {
                    return $n;
                };
                $n++;

                return $c();
            }
        "#}
    }

    test_lint_success! {
        name = get_defined_vars_and_include_read_every_variable,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function uses_get_defined_vars(): array {
                $unused = 1;
                $used = 2;

                return get_defined_vars();
            }

            function includes_template(string $title): void {
                $unused = 1;

                require __DIR__ . '/template.php';
            }
        "#}
    }

    test_lint_success! {
        name = issue_3200_write_through_a_reference_is_used,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function set_at_path(array &$data, string $path, mixed $value): void
            {
                $cursor = &$data;
                foreach (explode('.', $path) as $key) {
                    $cursor = &$cursor[$key];
                }
                $cursor = $value;
            }

            function list_reference(array $pair): array
            {
                [, &$second] = $pair;
                $second = 2;
                return $pair;
            }

            function foreach_reference(array $items): array
            {
                foreach ($items as &$item) {
                    $item = 1;
                }
                $item = 2;
                return $items;
            }

            function array_reference(): array
            {
                $count = 0;
                $seen = ['count' => &$count];
                $count = 3;
                return $seen;
            }
        "#}
    }

    test_lint_success! {
        name = issue_3200_index_of_a_destructured_element_is_read,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function store_at(array $map): array
            {
                $key = 'a';
                [$map[$key]] = [1];
                return $map;
            }

            function list_key(array $pair): string
            {
                $key = 'a';
                [$key => $value] = $pair;
                return $value;
            }
        "#}
    }

    test_lint_success! {
        name = issue_3200_variable_bound_by_reference_writes_through,
        rule = NoRedundantVariableRule,
        code = indoc! {r#"
            <?php

            function reset_rows(array $data): array
            {
                $alias = &$data;
                $alias = [];
                return $data;
            }
        "#}
    }
}
