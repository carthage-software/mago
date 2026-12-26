use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Statement;
use mago_syntax::cst::Try;
use mago_syntax::cst::Variable;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

/// Rule that detects unnecessary variable assignment immediately before return.
///
/// This pattern:
/// ```php
/// $x = getValue();
/// return $x;
/// ```
///
/// Can be simplified to:
/// ```php
/// return getValue();
/// ```
#[derive(Debug, Clone)]
pub struct InlineVariableReturnRule {
    meta: &'static RuleMeta,
    cfg: InlineVariableReturnConfig,
}

level_config!(InlineVariableReturnConfig, Level::Warning);

impl LintRule for InlineVariableReturnRule {
    type Config = InlineVariableReturnConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "Inline Variable Return",
            code: "inline-variable-return",
            description: indoc! {"
                Detects unnecessary variable assignments immediately before returning the variable.

                When a variable is only used once right after being assigned, the assignment
                can be inlined into the return statement.
            "},
            good_example: indoc! {r"
                <?php

                function getValue() {
                    return computeResult();
                }

                function process() {
                    $result = computeResult();
                    log($result);
                    return $result;
                }
            "},
            bad_example: indoc! {r"
                <?php

                function getValue() {
                    $result = computeResult();
                    return $result;
                }

                function getArray() {
                    $arr = [1, 2, 3];
                    return $arr;
                }
            "},
            category: Category::Redundancy,
            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[
            NodeKind::Program,
            NodeKind::Block,
            NodeKind::Namespace,
            NodeKind::DeclareColonDelimitedBody,
            NodeKind::ForeachColonDelimitedBody,
            NodeKind::WhileColonDelimitedBody,
            NodeKind::ForColonDelimitedBody,
            NodeKind::IfColonDelimitedBody,
            NodeKind::IfColonDelimitedBodyElseIfClause,
            NodeKind::IfColonDelimitedBodyElseClause,
        ]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        if ctx.scope.get_function_like_scope().is_some_and(|function_like| function_like.is_by_ref()) {
            return;
        }

        let statements = match node {
            Node::Program(program) => program.statements.as_slice(),
            Node::Block(block) => block.statements.as_slice(),
            Node::Namespace(namespace) => namespace.statements().as_slice(),
            Node::DeclareColonDelimitedBody(body) => body.statements.as_slice(),
            Node::ForeachColonDelimitedBody(body) => body.statements.as_slice(),
            Node::WhileColonDelimitedBody(body) => body.statements.as_slice(),
            Node::ForColonDelimitedBody(body) => body.statements.as_slice(),
            Node::IfColonDelimitedBody(body) => body.statements.as_slice(),
            Node::IfColonDelimitedBodyElseIfClause(body) => body.statements.as_slice(),
            Node::IfColonDelimitedBodyElseClause(body) => body.statements.as_slice(),
            _ => return,
        };

        for window in statements.windows(2) {
            let [Statement::Expression(expr_stmt), Statement::Return(return_stmt)] = window else {
                continue;
            };

            let Expression::Assignment(assignment) = expr_stmt.expression else {
                continue;
            };

            if !assignment.operator.is_assign() {
                continue;
            }

            let Expression::Variable(Variable::Direct(assigned_var)) = assignment.lhs else {
                continue;
            };

            let Some(return_value) = &return_stmt.value else {
                continue;
            };

            let Expression::Variable(Variable::Direct(return_var)) = return_value else {
                continue;
            };

            if assigned_var.name != return_var.name {
                continue;
            }

            if is_bound_elsewhere(variable_scope(ctx, node), assigned_var.name) {
                continue;
            }

            if is_inside_try_with_finally(ctx) {
                continue;
            }

            let rhs_bytes = &ctx.source_file.contents[assignment.rhs.span().to_range_usize()];
            let Some(rhs_text) = std::str::from_utf8(rhs_bytes).ok().map(str::to_owned) else { continue };

            let issue = Issue::new(self.cfg.level(), "Variable assignment can be inlined into the return statement.")
                .with_code(self.meta.code)
                .with_annotation(
                    Annotation::primary(expr_stmt.span()).with_message("This assignment is immediately returned"),
                )
                .with_annotation(
                    Annotation::secondary(return_stmt.span()).with_message("The variable is only used here"),
                )
                .with_note("Assigning to a variable just to return it immediately is redundant.")
                .with_help(format!("Return the expression directly: `return {rhs_text};`"));

            ctx.collector.propose(issue, |edits| {
                let assign_span = expr_stmt.span();
                let delete_end = find_next_non_whitespace(ctx.source_file.contents.as_ref(), assign_span.end_offset());
                let delete_range = assign_span.start_offset()..delete_end;

                edits.push(TextEdit::delete(delete_range));

                let return_var_span = return_var.span;
                edits.push(TextEdit::replace(return_var_span, rhs_text));
            });
        }
    }
}

fn is_inside_try_with_finally<A>(ctx: &LintContext<'_, '_, A>) -> bool
where
    A: Arena,
{
    let mut depth = 0;
    while let Some(parent) = ctx.get_nth_parent(depth) {
        match parent {
            Node::Function(_) | Node::Method(_) | Node::Closure(_) | Node::PropertyHook(_) => return false,
            Node::Try(Try { finally_clause: Some(_), .. }) => return true,
            _ => {}
        }

        depth += 1;
    }

    false
}

/// The function-like node that owns the variables of `node`, or the whole program outside of one.
fn variable_scope<'ctx, 'arena, A>(ctx: &LintContext<'ctx, 'arena, A>, node: Node<'ctx, 'arena>) -> Node<'ctx, 'arena>
where
    A: Arena,
{
    let mut scope = node;
    let mut depth = 0;
    while let Some(parent) = ctx.get_nth_parent(depth) {
        scope = parent;
        if matches!(scope, Node::Function(_) | Node::Method(_) | Node::Closure(_) | Node::PropertyHook(_)) {
            break;
        }

        depth += 1;
    }

    scope
}

/// Whether the scope ties the variable to something that can still read it after the return: a by-reference
/// parameter or capture, a `static` or `global` declaration, or any other reference.
fn is_bound_elsewhere(scope: Node<'_, '_>, name: &[u8]) -> bool {
    let is_variable =
        |expression: &Expression<'_>| matches!(expression, Expression::Variable(Variable::Direct(v)) if v.name == name);

    scope.children().into_iter().any(|node| match node {
        Node::Function(_) | Node::Method(_) | Node::ArrowFunction(_) | Node::PropertyHook(_) => false,
        Node::Closure(closure) => {
            closure.use_clause.as_ref().is_some_and(|clause| is_bound_elsewhere(Node::ClosureUseClause(clause), name))
        }
        Node::FunctionLikeParameter(parameter) => parameter.ampersand.is_some() && parameter.variable.name == name,
        Node::ClosureUseClauseVariable(capture) => capture.ampersand.is_some() && capture.variable.name == name,
        Node::StaticItem(item) if item.variable().name == name => true,
        Node::Global(global) => {
            global.variables.iter().any(|variable| matches!(variable, Variable::Direct(v) if v.name == name))
        }
        Node::Assignment(Assignment { lhs, rhs: Expression::UnaryPrefix(rhs), .. })
            if rhs.operator.is_reference() && is_variable(lhs) =>
        {
            true
        }
        Node::UnaryPrefix(unary) if unary.operator.is_reference() && is_variable(unary.operand) => true,
        node => is_bound_elsewhere(node, name),
    })
}

/// Find the next non-whitespace character position after the given offset.
fn find_next_non_whitespace(bytes: &[u8], offset: u32) -> u32 {
    let mut pos = offset as usize;
    while pos < bytes.len() {
        match bytes[pos] {
            b' ' | b'\t' | b'\r' | b'\n' => pos += 1,
            _ => break,
        }
    }
    pos as u32
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::InlineVariableReturnRule;
    use crate::test_lint_failure;
    use crate::test_lint_success;

    test_lint_success! {
        name = valid_variable_used_multiple_times,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = computeResult();
                log($result);
                return $result;
            }
        "}
    }

    test_lint_success! {
        name = valid_different_variables,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = computeResult();
                return $other;
            }
        "}
    }

    test_lint_success! {
        name = valid_complex_return_expression,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = computeResult();
                return $result + 1;
            }
        "}
    }

    test_lint_success! {
        name = valid_not_simple_assignment,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result += 1;
                return $result;
            }
        "}
    }

    test_lint_success! {
        name = valid_return_without_value,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = computeResult();
                return;
            }
        "}
    }

    test_lint_success! {
        name = valid_not_consecutive,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = computeResult();
                doSomething();
                return $result;
            }
        "}
    }

    test_lint_success! {
        name = valid_array_destructuring,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                [$a, $b] = getValues();
                return $a;
            }
        "}
    }

    test_lint_success! {
        name = valid_closure_with_reference_capture,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = function() use (&$result) { return $result; };
                return $result;
            }
        "}
    }

    test_lint_success! {
        name = valid_parenthesized_closure_with_reference_capture,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = (function() use (&$result) { return $result; });
                return $result;
            }
        "}
    }

    test_lint_success! {
        name = valid_by_ref_function_with_variable_return,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function &test(): string {
                $string = '42';
                return $string;
            }
        "}
    }

    test_lint_success! {
        name = valid_by_ref_method_with_variable_return,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            class Foo {
                public function &getRef(): string {
                    $val = 'hello';
                    return $val;
                }
            }
        "}
    }

    test_lint_failure! {
        name = simple_function_call,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = computeResult();
                return $result;
            }
        "}
    }

    test_lint_failure! {
        name = array_literal,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getArray() {
                $arr = [1, 2, 3];
                return $arr;
            }
        "}
    }

    test_lint_failure! {
        name = new_expression,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getInstance() {
                $instance = new MyClass();
                return $instance;
            }
        "}
    }

    test_lint_failure! {
        name = arithmetic_expression,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function calculate() {
                $sum = $a + $b;
                return $sum;
            }
        "}
    }

    test_lint_failure! {
        name = string_literal,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getMessage() {
                $message = 'Hello, world!';
                return $message;
            }
        "}
    }

    test_lint_failure! {
        name = method_chain,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getResult() {
                $result = $this->service->process()->getData();
                return $result;
            }
        "}
    }

    test_lint_failure! {
        name = closure_with_value_capture,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = function() use ($result) { return $result; };
                return $result;
            }
        "}
    }

    test_lint_failure! {
        name = closure_with_different_reference_capture,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                $result = function() use (&$other) { return $other; };
                return $result;
            }
        "}
    }

    test_lint_success! {
        name = valid_variable_used_in_enclosing_finally,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue($condition) {
                try {
                    if ($condition) {
                        $result = new stdClass();
                        return $result;
                    }
                } finally {
                    $result->done = true;
                }
            }
        "}
    }

    test_lint_success! {
        name = valid_variable_visible_after_return,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function settings(): array {
                static $settings = null;
                if ($settings !== null) {
                    return $settings;
                }

                $settings = load_settings();
                return $settings;
            }

            function connect(): Connection {
                global $connection;

                $connection = new Connection();
                return $connection;
            }

            function parse(string $input, ?string &$error): ?string {
                $error = validate($input);
                return $error;
            }

            $count = 0;
            $next = function () use (&$count): int {
                $count = $count + 1;
                return $count;
            };

            class Repository {
                private array $items = [];

                public function item(string $key): Item {
                    $item = &$this->items[$key];
                    if ($item === null) {
                        $item = new Item($key);
                        return $item;
                    }

                    return $item;
                }

                public function total(array $prices): int {
                    $total = 0;
                    $this->onChange(function () use (&$total): void {
                        echo $total;
                    });

                    $total = array_sum($prices);
                    return $total;
                }
            }
        "}
    }

    test_lint_failure! {
        name = variables_of_other_functions_are_not_visible,
        rule = InlineVariableReturnRule,
        count = 3,
        code = indoc! {r"
            <?php

            function settings(array &$other, $value): array {
                static $cache = [];
                $value = load_settings($other, $cache);
                return $value;
            }

            function outer() {
                $callback = function (&$value) {
                    static $result;
                    $value = $result;
                };

                $result = new class($callback) {
                    public function run(&$result) {}
                };
                return $result;
            }

            function captured() {
                $value = 1;
                $callback = function () use (&$value) {
                    $result = $value;
                    return $result;
                };

                $callback();
            }
        "}
    }

    test_lint_failure! {
        name = top_level_variable_return,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            $result = computeResult();
            return $result;
        "}
    }

    test_lint_failure! {
        name = enclosing_try_without_finally,
        rule = InlineVariableReturnRule,
        code = indoc! {r"
            <?php

            function getValue() {
                try {
                    $result = computeResult();
                    return $result;
                } catch (Exception $exception) {
                    return null;
                }
            }
        "}
    }

    test_lint_failure! {
        name = function_like_inside_try_with_finally,
        rule = InlineVariableReturnRule,
        count = 4,
        code = indoc! {r"
            <?php

            try {
                function getValue() {
                    $result = computeResult();
                    return $result;
                }

                $object = new class {
                    public int $value {
                        get {
                            $result = computeResult();
                            return $result;
                        }
                    }

                    public function getValue() {
                        $result = computeResult();
                        return $result;
                    }
                };

                $closure = function () {
                    $result = computeResult();
                    return $result;
                };
            } finally {
                echo $result;
            }
        "}
    }
}
