use mago_algebra::AssertionMap;
use mago_allocator::Arena;

use itertools::Itertools;
use mago_algebra::AlgebraThresholds;
use mago_algebra::assertion_set::AssertionSet;
use mago_algebra::clause::Clause;
use mago_algebra::disjoin_clauses;
use mago_algebra::negate_formula;
use mago_codex::assertion::Assertion;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::union::TUnion;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::*;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::assertion::OtherValuePosition;
use crate::assertion::get_found_property_assertion;
use crate::assertion::get_isset_array_id;
use crate::assertion::get_isset_expression_id;
use crate::assertion::has_null_variable;
use crate::assertion::has_single_value;
use crate::assertion::scrape_assertions;
use crate::context::assertion::AssertionContext;
use crate::context::scope::var_has_root;
use crate::reconciler::path_part_count;
use crate::reconciler::resolve_literal_array_key;
use crate::resolver::function::is_builtin_function_call;
use crate::statement::r#loop::assignment_map_visitor::get_assigned_variable_ids;
use crate::utils::expression::expression_has_observable_side_effect;
use crate::utils::expression::expression_is_nullsafe;
use crate::utils::expression::get_access_base_expressions;
use crate::utils::expression::get_non_nullsafe_expression_id;
use crate::utils::misc::unwrap_expression;

/// Recursively traverses a conditional expression to generate a corresponding logical formula.
///
/// This function serves as the primary entry point for converting control flow conditions
/// (e.g., from `if`, `while`, or ternary expressions) into a set of logical clauses.
/// The resulting formula is represented in Disjunctive Normal Form (a vector of clauses
/// where each clause is a conjunction of assertions).
///
/// The function breaks down the expression by handling logical operators:
/// - **Binary `&&` and `||`**: Delegates to specialized handlers (`handle_binary_and_operation`,
///   `handle_binary_or_operation`) to correctly combine the formulas from the left and
///   right-hand sides.
/// - **Unary `!` (Not)**: Applies negation to the operand's formula. It includes an
///   optimization for De Morgan's laws, transforming `!(A || B)` into `!A && !B` and
///   `!(A && B)` into `!A || !B` before processing.
///
/// For any other expression (the base case of the recursion), it scrapes atomic
/// assertions and converts them into a set of clauses.
///
/// # Parameters
///
/// * `conditional_object_id`: The span of the overall conditional statement (e.g., the `if` keyword).
/// * `creating_object_id`: The span of the specific part of the expression currently being analyzed.
/// * `conditional`: The conditional expression to convert into a formula.
/// * `assertion_context`: The context required for generating assertions.
/// * `artifacts`: A mutable reference to the analysis artifacts.
/// * `algebra_thresholds`: Thresholds for controlling algebra operations complexity.
/// * `formula_size_threshold`: The maximum allowed formula size before returning `None`.
///
/// # Returns
///
/// Returns `Some(Vec<Clause>)` representing the logical formula. Returns `None` if the
/// formula's complexity exceeds the provided `formula_size_threshold` at
/// any point during the recursive process.
#[allow(clippy::too_many_arguments)]
fn get_boolean_literal_comparison_formula<A>(
    conditional_object_id: Span,
    creating_object_id: Span,
    other_side: &Expression,
    literal_is_true: bool,
    is_identical: bool,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    algebra_thresholds: &AlgebraThresholds,
    formula_size_threshold: u16,
) -> Option<Vec<Clause>>
where
    A: Arena,
{
    if let Some(var_name) = assertion_context.get_expression_id(other_side) {
        let assertion = if is_identical == literal_is_true { Assertion::Truthy } else { Assertion::Falsy };

        let mut clause_map = AssertionMap::default();
        let mut type_map = AssertionMap::default();
        type_map.insert(assertion.to_hash(), assertion);
        clause_map.insert(var_name, type_map);

        return Some(vec![Clause::new(
            clause_map,
            conditional_object_id,
            creating_object_id,
            Some(false),
            Some(true),
            Some(false),
        )]);
    }

    // A comparison with the opposite literal is a negation, which has its own clauses, as for `!empty($a?->b)`.
    let negated;
    let conditional = if is_identical == literal_is_true {
        other_side
    } else {
        negated = Expression::UnaryPrefix(UnaryPrefix {
            operator: UnaryPrefixOperator::Not(other_side.span()),
            operand: assertion_context.arena.alloc(other_side.clone()),
        });

        &negated
    };

    get_base_formula(
        conditional_object_id,
        creating_object_id,
        conditional,
        assertion_context,
        artifacts,
        algebra_thresholds,
        formula_size_threshold,
    )
}

pub fn get_formula<A>(
    conditional_object_id: Span,
    creating_object_id: Span,
    conditional: &Expression,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    algebra_thresholds: &AlgebraThresholds,
    formula_size_threshold: u16,
) -> Option<Vec<Clause>>
where
    A: Arena,
{
    let mut formula = get_base_formula(
        conditional_object_id,
        creating_object_id,
        conditional,
        assertion_context,
        artifacts,
        algebra_thresholds,
        formula_size_threshold,
    )?;

    normalize_array_key_clauses(&mut formula);
    add_conditional_assertion_clauses(
        conditional,
        true,
        &mut formula,
        conditional_object_id,
        creating_object_id,
        artifacts,
        formula_size_threshold,
    );

    if formula.len() > usize::from(formula_size_threshold) { None } else { Some(formula) }
}

fn get_base_formula<A>(
    conditional_object_id: Span,
    creating_object_id: Span,
    conditional: &Expression,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    algebra_thresholds: &AlgebraThresholds,
    formula_size_threshold: u16,
) -> Option<Vec<Clause>>
where
    A: Arena,
{
    let expression = unwrap_expression(conditional);

    // `boolval($x)` is true exactly when `(bool) $x` is.
    if let Expression::Call(Call::Function(call)) = expression
        && let Expression::Identifier(name) = call.function
        && let [Argument::Positional(argument)] = call.argument_list.arguments.as_slice()
        && argument.ellipsis.is_none()
        && {
            let resolved_name = assertion_context.resolved_names.get(name);
            resolved_name.eq_ignore_ascii_case(b"boolval")
                || (name.is_local()
                    && !assertion_context.resolved_names.is_imported(name)
                    && name.value().eq_ignore_ascii_case(b"boolval")
                    && assertion_context.codebase.get_function(resolved_name).is_none())
        }
    {
        return get_base_formula(
            conditional_object_id,
            creating_object_id,
            argument.value,
            assertion_context,
            artifacts,
            algebra_thresholds,
            formula_size_threshold,
        );
    }

    if let Expression::UnaryPrefix(UnaryPrefix {
        operator: UnaryPrefixOperator::BoolCast(..) | UnaryPrefixOperator::BooleanCast(..),
        operand,
    }) = expression
    {
        return get_base_formula(
            conditional_object_id,
            creating_object_id,
            operand,
            assertion_context,
            artifacts,
            algebra_thresholds,
            formula_size_threshold,
        );
    }

    if let Expression::Binary(binary) = expression {
        let against_boolean_literal =
            binary.lhs.is_true() || binary.lhs.is_false() || binary.rhs.is_true() || binary.rhs.is_false();
        let equality_operator = match binary.operator {
            _ if against_boolean_literal => None,
            BinaryOperator::NotIdentical(span) => Some(BinaryOperator::Identical(span)),
            BinaryOperator::NotEqual(span) | BinaryOperator::AngledNotEqual(span) => Some(BinaryOperator::Equal(span)),
            _ => None,
        };

        if let Some(operator) = equality_operator {
            let equality = Expression::Binary(Binary { lhs: binary.lhs, operator, rhs: binary.rhs });
            let clauses = get_base_formula(
                conditional_object_id,
                creating_object_id,
                &equality,
                assertion_context,
                artifacts,
                algebra_thresholds,
                formula_size_threshold,
            )?;

            return negate_formula(&clauses, algebra_thresholds);
        }

        if binary.operator.is_null_coalesce() && is_always_falsy_expression(binary.rhs, artifacts) {
            if let Expression::ArrayAccess(_) = unwrap_expression(binary.lhs)
                && artifacts
                    .get_expression_type(binary.lhs)
                    .is_none_or(|lhs_type| lhs_type.possibly_undefined() || lhs_type.can_be_null())
                && let Some(value_id) = get_isset_expression_id(binary.lhs, artifacts, assertion_context)
            {
                let mut formula = negate_formula(
                    &get_formula_from_assertions(
                        binary.lhs.span(),
                        binary.lhs.span(),
                        binary.lhs,
                        vec![WordMap::from_iter([(value_id, vec![vec![Assertion::IsNotIsset, Assertion::Falsy]])])],
                        formula_size_threshold,
                    )?,
                    algebra_thresholds,
                )?;

                add_access_base_clauses(
                    binary.lhs,
                    &mut formula,
                    binary.lhs.span(),
                    binary.lhs.span(),
                    assertion_context,
                    artifacts,
                );

                return Some(formula);
            }

            return get_base_formula(
                binary.lhs.span(),
                binary.lhs.span(),
                binary.lhs,
                assertion_context,
                artifacts,
                algebra_thresholds,
                formula_size_threshold,
            );
        }

        // `($x ?? D) === V` is `isset($x) && $x === V` when `D !== V`, and `!isset($x) || $x === V` when `D === V`.
        if let BinaryOperator::Identical(_) = binary.operator
            && let Some((coalesce, value)) =
                [(binary.lhs, binary.rhs), (binary.rhs, binary.lhs)].into_iter().find_map(|(coalesce, value)| {
                    match unwrap_expression(coalesce) {
                        Expression::Binary(coalesce) if coalesce.operator.is_null_coalesce() => Some((coalesce, value)),
                        _ => None,
                    }
                })
            && let Some(default) = get_int_or_string_literal(coalesce.rhs, artifacts)
            && let Some(value) = get_int_or_string_literal(value, artifacts)
            && has_only_array_bases(coalesce.lhs, artifacts)
            && let Some(value_id) = get_isset_expression_id(coalesce.lhs, artifacts, assertion_context)
        {
            let assertions = if default == value {
                vec![vec![Assertion::IsNotIsset, Assertion::IsIdentical(value)]]
            } else {
                vec![vec![Assertion::IsIsset], vec![Assertion::IsIdentical(value)]]
            };

            return get_formula_from_assertions(
                conditional_object_id,
                creating_object_id,
                expression,
                vec![WordMap::from_iter([(value_id, assertions)])],
                formula_size_threshold,
            );
        }

        if matches!(binary.operator, BinaryOperator::And(_) | BinaryOperator::LowAnd(_)) {
            return handle_binary_and_operation(
                conditional_object_id,
                binary.lhs,
                binary.rhs,
                assertion_context,
                artifacts,
                algebra_thresholds,
                formula_size_threshold,
            );
        }

        if matches!(binary.operator, BinaryOperator::Or(_) | BinaryOperator::LowOr(_)) {
            return handle_binary_or_operation(
                conditional_object_id,
                binary.lhs,
                binary.rhs,
                assertion_context,
                artifacts,
                algebra_thresholds,
                formula_size_threshold,
            );
        }

        if matches!(binary.operator, BinaryOperator::LowXor(_)) {
            let left = get_base_formula(
                conditional_object_id,
                binary.lhs.span(),
                binary.lhs,
                assertion_context,
                artifacts,
                algebra_thresholds,
                formula_size_threshold,
            )?;
            let right = get_base_formula(
                conditional_object_id,
                binary.rhs.span(),
                binary.rhs,
                assertion_context,
                artifacts,
                algebra_thresholds,
                formula_size_threshold,
            )?;
            let neither_false = disjoin_clauses(
                negate_formula(&left, algebra_thresholds)?,
                negate_formula(&right, algebra_thresholds)?,
                conditional_object_id,
                algebra_thresholds,
            );
            let mut clauses = disjoin_clauses(left, right, conditional_object_id, algebra_thresholds);
            clauses.extend(neither_false);

            return (clauses.len() <= usize::from(formula_size_threshold)).then_some(clauses);
        }

        if let BinaryOperator::Identical(_)
        | BinaryOperator::NotIdentical(_)
        | BinaryOperator::Equal(_)
        | BinaryOperator::NotEqual(_)
        | BinaryOperator::AngledNotEqual(_) = binary.operator
        {
            let check_boolean = |expr: &Expression| -> (bool, bool) {
                if expr.is_true() {
                    return (true, false);
                }

                if expr.is_false() {
                    return (false, true);
                }

                artifacts.get_expression_type(expr).map_or((false, false), |t| {
                    if t.is_true() {
                        (true, false)
                    } else if t.is_false() {
                        (false, true)
                    } else {
                        (false, false)
                    }
                })
            };

            let is_identical = matches!(binary.operator, BinaryOperator::Identical(_) | BinaryOperator::Equal(_));
            let (left_is_true, left_is_false) = check_boolean(binary.lhs);
            let (right_is_true, right_is_false) = check_boolean(binary.rhs);

            let right_is_literal = binary.rhs.is_true() || binary.rhs.is_false();

            let boolean_comparison = match (left_is_true || left_is_false, right_is_true || right_is_false) {
                (true, _) if !right_is_literal => Some((binary.rhs, left_is_true)),
                (_, true) => Some((binary.lhs, right_is_true)),
                _ => None,
            };

            if let Some((other_side, literal_is_true)) = boolean_comparison
                && artifacts.get_expression_type(other_side).is_some_and(|ty| ty.is_bool())
            {
                let mut formula = get_boolean_literal_comparison_formula(
                    conditional_object_id,
                    creating_object_id,
                    other_side,
                    literal_is_true,
                    is_identical,
                    assertion_context,
                    artifacts,
                    algebra_thresholds,
                    formula_size_threshold,
                )?;

                add_access_condition_clauses(
                    expression,
                    &mut formula,
                    conditional_object_id,
                    creating_object_id,
                    assertion_context,
                    artifacts,
                );

                return Some(formula);
            }
        }
    }

    if let Expression::UnaryPrefix(unary_prefix) = expression
        && unary_prefix.operator.is_not()
    {
        if let Expression::Construct(Construct::Isset(isset_construct)) = unary_prefix.operand
            && isset_construct.values.len() > 1
        {
            let scraped_assertions = scrape_assertions(unary_prefix.operand, artifacts, assertion_context);

            let mut clauses = Vec::new();

            for assertions in scraped_assertions {
                for (var, anded_types) in assertions {
                    let var = if let Some(stripped) = var.as_bytes().strip_prefix(b"=") {
                        mago_word::word(stripped)
                    } else {
                        var
                    };

                    for orred_types in anded_types {
                        let has_equality =
                            orred_types.first().is_some_and(mago_codex::assertion::Assertion::has_equality);
                        let mapped_orred_types = orred_types
                            .into_iter()
                            .map(|orred_type| (orred_type.to_hash(), orred_type))
                            .collect::<AssertionMap<_, _>>();

                        clauses.push(Clause::new(
                            {
                                let mut map = AssertionMap::default();
                                map.insert(var, mapped_orred_types);
                                map
                            },
                            conditional_object_id,
                            creating_object_id,
                            Some(false),
                            Some(true),
                            Some(has_equality),
                        ));

                        if clauses.len() > usize::from(formula_size_threshold) {
                            return None;
                        }
                    }
                }
            }

            return negate_formula(&clauses, algebra_thresholds);
        }

        if let Expression::Binary(binary_expression) = unwrap_expression(unary_prefix.operand)
            && !artifacts
                .short_circuit_assignment_types
                .contains_key(&(binary_expression.start_offset(), binary_expression.end_offset()))
        {
            if matches!(binary_expression.operator, BinaryOperator::Or(_) | BinaryOperator::LowOr(_)) {
                return handle_binary_and_operation(
                    conditional_object_id,
                    &Expression::UnaryPrefix(UnaryPrefix {
                        operator: unary_prefix.operator.clone(),
                        operand: assertion_context.arena.alloc(binary_expression.lhs.clone()),
                    }),
                    &Expression::UnaryPrefix(UnaryPrefix {
                        operator: unary_prefix.operator.clone(),
                        operand: assertion_context.arena.alloc(binary_expression.rhs.clone()),
                    }),
                    assertion_context,
                    artifacts,
                    algebra_thresholds,
                    formula_size_threshold,
                );
            }

            if matches!(binary_expression.operator, BinaryOperator::And(_) | BinaryOperator::LowAnd(_)) {
                return handle_binary_or_operation(
                    conditional_object_id,
                    &Expression::UnaryPrefix(UnaryPrefix {
                        operator: unary_prefix.operator.clone(),
                        operand: assertion_context.arena.alloc(binary_expression.lhs.clone()),
                    }),
                    &Expression::UnaryPrefix(UnaryPrefix {
                        operator: unary_prefix.operator.clone(),
                        operand: assertion_context.arena.alloc(binary_expression.rhs.clone()),
                    }),
                    assertion_context,
                    artifacts,
                    algebra_thresholds,
                    formula_size_threshold,
                );
            }
        }

        let unary_operand_span = unary_prefix.operand.span();
        let mut negated = negate_formula(
            &get_base_formula(
                conditional_object_id,
                unary_operand_span,
                unary_prefix.operand,
                assertion_context,
                artifacts,
                algebra_thresholds,
                formula_size_threshold,
            )?,
            algebra_thresholds,
        )?;

        if let Expression::Construct(Construct::Empty(empty)) = unwrap_expression(unary_prefix.operand) {
            add_access_base_clauses(
                empty.value,
                &mut negated,
                conditional_object_id,
                creating_object_id,
                assertion_context,
                artifacts,
            );

            if let Some((object_id, assertion)) =
                get_found_property_assertion(empty.value, artifacts, assertion_context)
            {
                negated.push(Clause::new(
                    AssertionMap::from_iter([(object_id, AssertionMap::from_iter([(assertion.to_hash(), assertion)]))]),
                    conditional_object_id,
                    creating_object_id,
                    None,
                    None,
                    None,
                ));
            }
        }

        return if negated.len() > usize::from(formula_size_threshold) { None } else { Some(negated) };
    }

    if let Expression::Conditional(conditional_expr) = expression
        && let Some(then) = conditional_expr.then
        && is_always_falsy_expression(conditional_expr.r#else, artifacts)
    {
        return handle_binary_and_operation(
            conditional_object_id,
            conditional_expr.condition,
            then,
            assertion_context,
            artifacts,
            algebra_thresholds,
            formula_size_threshold,
        );
    }

    if let Expression::Conditional(conditional_expr) = expression
        && conditional_expr.then.is_none()
    {
        return handle_binary_or_operation(
            conditional_object_id,
            conditional_expr.condition,
            conditional_expr.r#else,
            assertion_context,
            artifacts,
            algebra_thresholds,
            formula_size_threshold,
        );
    }

    // `$a ? $b : $c` is `($a && $b) || (!$a && $c)`, unless it assigns a variable the other operands test.
    if let Expression::Conditional(conditional_expr) = expression
        && let Some(then) = conditional_expr.then
        && get_assigned_variable_ids(expression).is_empty()
    {
        let negated_condition = Expression::UnaryPrefix(UnaryPrefix {
            operator: UnaryPrefixOperator::Not(conditional_expr.condition.span()),
            operand: conditional_expr.condition,
        });

        let arm = |condition: &Expression, value: &Expression| {
            if is_always_truthy_expression(value, artifacts) {
                get_base_formula(
                    conditional_object_id,
                    condition.span(),
                    condition,
                    assertion_context,
                    artifacts,
                    algebra_thresholds,
                    formula_size_threshold,
                )
            } else {
                handle_binary_and_operation(
                    conditional_object_id,
                    condition,
                    value,
                    assertion_context,
                    artifacts,
                    algebra_thresholds,
                    formula_size_threshold,
                )
            }
        };

        let when_true = arm(conditional_expr.condition, then)?;
        let when_false = arm(&negated_condition, conditional_expr.r#else)?;

        let clauses = disjoin_clauses(when_true, when_false, conditional_object_id, algebra_thresholds);

        return if clauses.len() > usize::from(formula_size_threshold) { None } else { Some(clauses) };
    }

    if let Expression::Call(Call::Function(call)) = expression
        && let Some((needle, values)) = get_written_values_of_strict_search(call, assertion_context, artifacts)
    {
        return get_strict_search_formula(
            conditional_object_id,
            call,
            needle,
            &values,
            assertion_context,
            artifacts,
            algebra_thresholds,
            formula_size_threshold,
        );
    }

    let mut formula = get_formula_from_assertions(
        conditional_object_id,
        creating_object_id,
        expression,
        scrape_assertions(expression, artifacts, assertion_context),
        formula_size_threshold,
    )?;

    add_access_condition_clauses(
        expression,
        &mut formula,
        conditional_object_id,
        creating_object_id,
        assertion_context,
        artifacts,
    );

    if formula.len() > usize::from(formula_size_threshold) { None } else { Some(formula) }
}

fn get_written_values_of_strict_search<'ast, 'arena, A>(
    call: &'ast FunctionCall<'arena>,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
) -> Option<(&'ast Expression<'arena>, Vec<&'ast Expression<'arena>>)>
where
    A: Arena,
{
    let [Argument::Positional(needle), Argument::Positional(haystack), Argument::Positional(strict)] =
        call.argument_list.arguments.as_slice()
    else {
        return None;
    };

    let (Expression::Array(Array { elements, .. }) | Expression::LegacyArray(LegacyArray { elements, .. })) =
        unwrap_expression(haystack.value)
    else {
        return None;
    };

    let needle_type = artifacts.get_expression_type(needle.value)?;
    let has_known_needle = needle_type.is_single()
        && (needle_type.is_null() || has_single_value(needle_type.get_single()))
        && assertion_context.get_expression_id(needle.value).is_none();
    if !has_known_needle
        || !artifacts.get_expression_type(strict.value).is_some_and(TUnion::is_true)
        || !is_builtin_function_call(call, b"in_array", assertion_context.resolved_names, assertion_context.codebase)
    {
        return None;
    }

    let values = elements
        .iter()
        .map(|element| match element {
            ArrayElement::Value(element) => Some(element.value),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;

    values.iter().any(|value| assertion_context.get_expression_id(value).is_some()).then_some((needle.value, values))
}

#[allow(clippy::too_many_arguments)]
fn get_strict_search_formula<A>(
    conditional_object_id: Span,
    call: &FunctionCall,
    needle: &Expression,
    values: &[&Expression],
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    algebra_thresholds: &AlgebraThresholds,
    formula_size_threshold: u16,
) -> Option<Vec<Clause>>
where
    A: Arena,
{
    let mut clauses: Option<Vec<Clause>> = None;
    for value in values {
        let comparison_clauses = get_base_formula(
            conditional_object_id,
            value.span(),
            &Expression::Binary(Binary { lhs: value, operator: BinaryOperator::Identical(call.span()), rhs: needle }),
            assertion_context,
            artifacts,
            algebra_thresholds,
            formula_size_threshold,
        )?;

        clauses = Some(match clauses {
            Some(clauses) => disjoin_clauses(clauses, comparison_clauses, conditional_object_id, algebra_thresholds),
            None => comparison_clauses,
        });
    }

    clauses.filter(|clauses| clauses.len() <= usize::from(formula_size_threshold))
}

fn add_access_condition_clauses<A>(
    expression: &Expression,
    formula: &mut Vec<Clause>,
    conditional_object_id: Span,
    creating_object_id: Span,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
) where
    A: Arena,
{
    match unwrap_expression(expression) {
        Expression::Binary(binary) if matches!(binary.operator, BinaryOperator::Instanceof(_)) => {
            add_access_base_clauses(
                unwrap_coalesced_with_null(binary.lhs),
                formula,
                conditional_object_id,
                creating_object_id,
                assertion_context,
                artifacts,
            );
        }
        Expression::Binary(binary)
            if matches!(
                binary.operator,
                BinaryOperator::NotEqual(_) | BinaryOperator::NotIdentical(_) | BinaryOperator::AngledNotEqual(_)
            ) && let Some(position) = has_null_variable(binary.lhs, binary.rhs, artifacts) =>
        {
            let operand = match position {
                OtherValuePosition::Left => binary.rhs,
                OtherValuePosition::Right => binary.lhs,
            };

            add_access_base_clauses(
                operand,
                formula,
                conditional_object_id,
                creating_object_id,
                assertion_context,
                artifacts,
            );
        }
        Expression::Binary(binary)
            if matches!(binary.operator, BinaryOperator::Equal(_) | BinaryOperator::Identical(_))
                && let Some(position) = has_null_variable(binary.lhs, binary.rhs, artifacts) =>
        {
            let operand = match position {
                OtherValuePosition::Left => binary.rhs,
                OtherValuePosition::Right => binary.lhs,
            };

            let operand = match unwrap_expression(operand) {
                Expression::Binary(Binary { lhs, operator: BinaryOperator::NullCoalesce(_), rhs })
                    if expression_is_nullsafe(lhs)
                        && matches!(unwrap_expression(rhs), Expression::Literal(Literal::Null(_))) =>
                {
                    lhs
                }
                _ => operand,
            };

            add_null_equality_base_clauses(operand, formula, assertion_context, artifacts);
        }
        Expression::Binary(binary)
            if matches!(
                binary.operator,
                BinaryOperator::Identical(_)
                    | BinaryOperator::NotIdentical(_)
                    | BinaryOperator::Equal(_)
                    | BinaryOperator::NotEqual(_)
                    | BinaryOperator::AngledNotEqual(_)
            ) =>
        {
            let is_strict = matches!(binary.operator, BinaryOperator::Identical(_) | BinaryOperator::NotIdentical(_));
            let never_equals_null = |ty: &TUnion| if is_strict { !ty.can_be_null() } else { ty.is_always_truthy() };

            let access_operand = if !get_access_base_expressions(binary.lhs, artifacts).is_empty()
                && artifacts.get_expression_type(binary.rhs).is_some_and(never_equals_null)
            {
                Some(binary.lhs)
            } else if !get_access_base_expressions(binary.rhs, artifacts).is_empty()
                && artifacts.get_expression_type(binary.lhs).is_some_and(never_equals_null)
            {
                Some(binary.rhs)
            } else {
                None
            };

            if let Some(operand) = access_operand {
                if matches!(
                    binary.operator,
                    BinaryOperator::NotIdentical(_) | BinaryOperator::NotEqual(_) | BinaryOperator::AngledNotEqual(_)
                ) {
                    add_null_equality_base_clauses(operand, formula, assertion_context, artifacts);
                } else {
                    add_access_base_clauses(
                        operand,
                        formula,
                        conditional_object_id,
                        creating_object_id,
                        assertion_context,
                        artifacts,
                    );
                }
            }
        }
        Expression::Binary(binary)
            if matches!(
                binary.operator,
                BinaryOperator::GreaterThan(_)
                    | BinaryOperator::GreaterThanOrEqual(_)
                    | BinaryOperator::LessThan(_)
                    | BinaryOperator::LessThanOrEqual(_)
            ) =>
        {
            let number_is_truthy = |expression: &Expression| {
                artifacts.get_expression_type(expression).and_then(|number| {
                    number
                        .get_single_literal_int_value()
                        .map(|value| value != 0)
                        .or_else(|| number.get_single_literal_float_value().map(|value| value != 0.0))
                })
            };

            let (operand, null_holds) = if let Some(truthy) = number_is_truthy(binary.rhs) {
                let null_holds = match binary.operator {
                    BinaryOperator::GreaterThan(_) => false,
                    BinaryOperator::GreaterThanOrEqual(_) => !truthy,
                    BinaryOperator::LessThan(_) => truthy,
                    _ => true,
                };

                (binary.lhs, null_holds)
            } else if let Some(truthy) = number_is_truthy(binary.lhs) {
                let null_holds = match binary.operator {
                    BinaryOperator::LessThan(_) => false,
                    BinaryOperator::LessThanOrEqual(_) => !truthy,
                    BinaryOperator::GreaterThan(_) => truthy,
                    _ => true,
                };

                (binary.rhs, null_holds)
            } else {
                return;
            };

            if !null_holds && !get_access_base_expressions(operand, artifacts).is_empty() {
                add_access_base_clauses(
                    operand,
                    formula,
                    conditional_object_id,
                    creating_object_id,
                    assertion_context,
                    artifacts,
                );
            }
        }
        Expression::Construct(Construct::Isset(isset)) => {
            for value in isset.values.iter() {
                add_access_base_clauses(
                    value,
                    formula,
                    conditional_object_id,
                    creating_object_id,
                    assertion_context,
                    artifacts,
                );
            }
        }
        Expression::Call(Call::Function(call))
            if let Some(needle) = call.argument_list.arguments.first()
                && !needle.is_unpacked()
                && expression_is_nullsafe(needle.value())
                && is_builtin_function_call(
                    call,
                    b"in_array",
                    assertion_context.resolved_names,
                    assertion_context.codebase,
                )
                && let Some(needle_id) = assertion_context.get_expression_id(needle.value())
                && let Some(subject_id) = get_non_nullsafe_expression_id(needle_id) =>
        {
            let Some(clause) = formula.iter_mut().find(|clause| {
                clause.possibilities.len() == 1
                    && clause.possibilities.get(&needle_id).is_some_and(|assertions| {
                        !assertions.is_empty()
                            && assertions.values().all(|assertion| match assertion {
                                Assertion::IsIdentical(atomic) => !atomic.is_null(),
                                Assertion::IsType(TAtomic::Object(_)) => true,
                                Assertion::InArray(ty) => !ty.can_be_null(),
                                _ => false,
                            })
                    })
            }) else {
                return;
            };

            if call
                .argument_list
                .arguments
                .iter()
                .skip(1)
                .any(|argument| argument_may_mutate(Node::Expression(argument.value())))
            {
                return;
            }

            let Some(assertions) = clause.possibilities.shift_remove(&needle_id) else {
                return;
            };

            *clause = Clause::new(
                AssertionMap::from_iter([(subject_id, assertions)]),
                clause.condition_span,
                clause.span,
                Some(clause.wedge),
                Some(clause.reconcilable),
                Some(clause.generated),
            );

            add_access_base_clauses(
                needle.value(),
                formula,
                conditional_object_id,
                creating_object_id,
                assertion_context,
                artifacts,
            );
        }
        Expression::Call(Call::Function(call))
            if let Expression::Identifier(name) = call.function
                && call.argument_list.arguments.len() == 1 =>
        {
            let resolved_name = assertion_context.resolved_names.get(name);
            let is_null = resolved_name.eq_ignore_ascii_case(b"is_null")
                || (name.is_local()
                    && !assertion_context.resolved_names.is_imported(name)
                    && name.value().eq_ignore_ascii_case(b"is_null")
                    && assertion_context.codebase.get_function(resolved_name).is_none());

            let first_argument = call.argument_list.arguments.first().filter(|argument| !argument.is_unpacked());
            if is_null && let Some(argument) = first_argument {
                add_null_equality_base_clauses(argument.value(), formula, assertion_context, artifacts);
            } else if let Some(argument) = first_argument
                && is_non_null_type_check(resolved_name)
                && !matches!(argument, mago_syntax::cst::Argument::Named(_))
            {
                add_access_base_clauses(
                    unwrap_coalesced_with_null(argument.value()),
                    formula,
                    conditional_object_id,
                    creating_object_id,
                    assertion_context,
                    artifacts,
                );
            }
        }
        Expression::Assignment(assignment) if matches!(assignment.operator, AssignmentOperator::Assign(_)) => {
            add_access_base_clauses(
                assignment.rhs,
                formula,
                conditional_object_id,
                creating_object_id,
                assertion_context,
                artifacts,
            );
        }
        _ => add_access_base_clauses(
            expression,
            formula,
            conditional_object_id,
            creating_object_id,
            assertion_context,
            artifacts,
        ),
    }
}

fn unwrap_coalesced_with_null<'ast, 'arena>(expression: &'ast Expression<'arena>) -> &'ast Expression<'arena> {
    match unwrap_expression(expression) {
        Expression::Binary(Binary { lhs, operator: BinaryOperator::NullCoalesce(_), rhs })
            if matches!(unwrap_expression(rhs), Expression::Literal(Literal::Null(_))) =>
        {
            lhs
        }
        expression => expression,
    }
}

/// The built-in type checks that are false for `null`, so a true one says the value was read.
fn is_non_null_type_check(name: &[u8]) -> bool {
    let name = name.strip_prefix(b"\\").unwrap_or(name);
    [
        b"is_int".as_slice(),
        b"is_integer",
        b"is_long",
        b"is_string",
        b"is_float",
        b"is_double",
        b"is_bool",
        b"is_array",
        b"is_object",
        b"is_numeric",
        b"is_scalar",
        b"is_iterable",
        b"is_countable",
        b"is_callable",
        b"is_resource",
    ]
    .iter()
    .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

fn argument_may_mutate(node: Node<'_, '_>) -> bool {
    match node {
        Node::Call(_) | Node::Instantiation(_) | Node::AnonymousClass(_) | Node::Pipe(_) | Node::Construct(_) => {
            return true;
        }
        Node::Expression(expression) if expression_has_observable_side_effect(expression) => return true,
        _ => {}
    }

    let mut may_mutate = false;
    node.visit_children(|child| may_mutate = may_mutate || argument_may_mutate(child));

    may_mutate
}

fn add_conditional_assertion_clauses(
    expression: &Expression,
    when_true: bool,
    formula: &mut Vec<Clause>,
    conditional_object_id: Span,
    creating_object_id: Span,
    artifacts: &AnalysisArtifacts,
    formula_size_threshold: u16,
) {
    let assertions = collect_conditional_assertions(expression, when_true, artifacts, formula_size_threshold);
    for (variable, assertion_set) in assertions {
        for assertions in assertion_set {
            let Some(first_assertion) = assertions.first() else {
                continue;
            };

            let generated = first_assertion.has_equality();
            let possibilities = AssertionMap::from_iter([(
                variable,
                assertions.into_iter().map(|assertion| (assertion.to_hash(), assertion)).collect(),
            )]);

            formula.push(Clause::new(
                possibilities,
                conditional_object_id,
                creating_object_id,
                Some(false),
                Some(true),
                Some(generated),
            ));
        }
    }
}

fn collect_conditional_assertions(
    expression: &Expression,
    when_true: bool,
    artifacts: &AnalysisArtifacts,
    formula_size_threshold: u16,
) -> WordMap<AssertionSet> {
    collect_conditional_assertions_inner(expression, when_true, artifacts, false, formula_size_threshold)
}

fn collect_conditional_assertions_inner(
    expression: &Expression,
    when_true: bool,
    artifacts: &AnalysisArtifacts,
    include_non_equality: bool,
    formula_size_threshold: u16,
) -> WordMap<AssertionSet> {
    let expression = unwrap_expression(expression);
    match expression {
        Expression::Call(call) => {
            let range = (call.span().start.offset, call.span().end.offset);
            if when_true {
                let mut assertions = artifacts.if_true_assertions.get(&range).cloned().unwrap_or_default();
                if !include_non_equality {
                    assertions.retain(|_, assertion_set| {
                        assertion_set.retain(|assertions| assertions.iter().any(Assertion::has_equality));
                        !assertion_set.is_empty()
                    });
                }

                assertions
            } else {
                artifacts.if_false_assertions.get(&range).cloned().unwrap_or_default()
            }
        }
        Expression::UnaryPrefix(unary) if unary.operator.is_not() => collect_conditional_assertions_inner(
            unary.operand,
            !when_true,
            artifacts,
            include_non_equality,
            formula_size_threshold,
        ),
        Expression::Assignment(assignment) if matches!(assignment.operator, AssignmentOperator::Assign(_)) => {
            let mut assertions = collect_conditional_assertions_inner(
                assignment.rhs,
                when_true,
                artifacts,
                include_non_equality,
                formula_size_threshold,
            );

            // The right side speaks of the old value of what the assignment overwrites.
            if let Expression::Variable(Variable::Direct(target)) = unwrap_expression(assignment.lhs) {
                let target = word(target.name);
                assertions.retain(|variable, _| !var_has_root(*variable, target));
            }

            assertions
        }
        Expression::Binary(binary)
            if matches!(
                binary.operator,
                BinaryOperator::And(_) | BinaryOperator::LowAnd(_) | BinaryOperator::Or(_) | BinaryOperator::LowOr(_)
            ) =>
        {
            let mut assertions = collect_conditional_assertions_inner(
                binary.lhs,
                when_true,
                artifacts,
                include_non_equality,
                formula_size_threshold,
            );
            let right_assertions = collect_conditional_assertions_inner(
                binary.rhs,
                when_true,
                artifacts,
                include_non_equality,
                formula_size_threshold,
            );

            let assigned_types =
                artifacts.short_circuit_assignment_types.get(&(binary.start_offset(), binary.end_offset()));

            if let Some(assigned_types) = assigned_types {
                assertions.retain(|variable, assertions| {
                    !assigned_types.when_true.keys().chain(assigned_types.when_false.keys()).any(|assigned| {
                        var_has_root(*variable, *assigned)
                            || assertions.iter().flatten().any(|assertion| {
                                assertion
                                    .referenced_variable()
                                    .is_some_and(|referenced| var_has_root(referenced, *assigned))
                            })
                    })
                });
            }

            let is_conjunction = matches!(binary.operator, BinaryOperator::And(_) | BinaryOperator::LowAnd(_));
            if is_conjunction == when_true {
                extend_conditional_assertions(&mut assertions, right_assertions);
            } else {
                disjoin_conditional_assertions(&mut assertions, right_assertions, formula_size_threshold);
            }

            if let Some(assigned_types) = assigned_types {
                let branch_types = if when_true { &assigned_types.when_true } else { &assigned_types.when_false };
                for (variable, ty) in
                    branch_types.iter().filter(|(_, ty)| !ty.is_vanilla_mixed() && !ty.possibly_undefined())
                {
                    assertions
                        .entry(*variable)
                        .or_default()
                        .push(ty.types.iter().cloned().map(Assertion::IsType).collect());
                }
            }

            assertions
        }
        Expression::Binary(binary)
            if matches!(binary.operator, BinaryOperator::Identical(_) | BinaryOperator::NotIdentical(_))
                || matches!(
                    binary.operator,
                    BinaryOperator::Equal(_) | BinaryOperator::NotEqual(_) | BinaryOperator::AngledNotEqual(_)
                ) && (binary.lhs.is_true()
                    || binary.lhs.is_false()
                    || binary.rhs.is_true()
                    || binary.rhs.is_false()) =>
        {
            let boolean_literal = |expression: &Expression| {
                if expression.is_true() {
                    Some(true)
                } else if expression.is_false() {
                    Some(false)
                } else {
                    artifacts.get_expression_type(expression).and_then(|ty| {
                        if ty.is_true() {
                            Some(true)
                        } else if ty.is_false() {
                            Some(false)
                        } else {
                            None
                        }
                    })
                }
            };

            let right_is_literal = binary.rhs.is_true() || binary.rhs.is_false();
            let (other, literal) = if !right_is_literal && let Some(literal) = boolean_literal(binary.lhs) {
                (binary.rhs, literal)
            } else if let Some(literal) = boolean_literal(binary.rhs) {
                (binary.lhs, literal)
            } else {
                return WordMap::default();
            };

            let is_equality = matches!(binary.operator, BinaryOperator::Equal(_) | BinaryOperator::Identical(_));
            let is_strict = matches!(binary.operator, BinaryOperator::Identical(_) | BinaryOperator::NotIdentical(_));
            let other_is_bool = artifacts.get_expression_type(other).is_some_and(|ty| ty.is_bool());
            if !is_strict && !other_is_bool {
                return WordMap::default();
            }

            let other_when_true = if is_equality { when_true == literal } else { when_true != literal };

            let include_non_equality = is_equality == when_true || other_is_bool;

            collect_conditional_assertions_inner(
                other,
                other_when_true,
                artifacts,
                include_non_equality,
                formula_size_threshold,
            )
        }
        _ => WordMap::default(),
    }
}

fn extend_conditional_assertions(target: &mut WordMap<AssertionSet>, assertions: WordMap<AssertionSet>) {
    for (variable, assertion_set) in assertions {
        target.entry(variable).or_default().extend(assertion_set);
    }
}

fn disjoin_conditional_assertions(
    target: &mut WordMap<AssertionSet>,
    assertions: WordMap<AssertionSet>,
    formula_size_threshold: u16,
) {
    target.retain(|variable, left| {
        let Some(right) = assertions.get(variable) else {
            return false;
        };

        if left.len().saturating_mul(right.len()) > usize::from(formula_size_threshold) {
            return false;
        }

        // Either operand can establish the condition, so retain only shared variables
        // and distribute OR over their conjunctions without negating one-way assertions.
        *left = left
            .iter()
            .cartesian_product(right)
            .map(|(left, right)| left.iter().chain(right).cloned().collect())
            .collect();

        !left.is_empty()
    });
}

pub(crate) fn add_access_base_clauses<A>(
    expression: &Expression,
    formula: &mut Vec<Clause>,
    conditional_object_id: Span,
    creating_object_id: Span,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
) where
    A: Arena,
{
    for base in get_access_base_expressions(expression, artifacts).into_iter().rev() {
        push_not_null_clause(base, formula, conditional_object_id, creating_object_id, assertion_context);
    }

    // A property read on `false` gives nothing, so an object-or-`false` holder of a read property is an object.
    let mut current = unwrap_expression(expression);
    while let Expression::Access(Access::Property(PropertyAccess { object, .. })) = current {
        if artifacts
            .get_expression_type(object)
            .is_some_and(|object_type| object_type.has_object_type() && object_type.types.iter().any(TAtomic::is_false))
            && let Some(object_id) = assertion_context.get_expression_id(object)
        {
            push_assertion_clause_for_id(
                object_id,
                Assertion::IsNotType(TAtomic::Scalar(TScalar::r#false())),
                formula,
                conditional_object_id,
                creating_object_id,
            );
        }

        current = unwrap_expression(object);
    }

    if get_isset_expression_id(expression, artifacts, assertion_context).is_none()
        && let Some(array_id) = get_isset_array_id(expression, artifacts, assertion_context)
    {
        let assertion = Assertion::IsEqualIsset;
        formula.push(Clause::new(
            AssertionMap::from_iter([(array_id, AssertionMap::from_iter([(assertion.to_hash(), assertion)]))]),
            conditional_object_id,
            creating_object_id,
            Some(false),
            Some(true),
            Some(true),
        ));
    }

    push_non_nullsafe_not_null_clause(
        expression,
        formula,
        conditional_object_id,
        creating_object_id,
        assertion_context,
    );

    let Some(expression_id) = assertion_context.get_expression_id(expression) else {
        return;
    };

    let Some(non_nullsafe_id) = get_non_nullsafe_expression_id(expression_id) else {
        return;
    };

    for clause in formula.iter_mut() {
        if !clause.possibilities.contains_key(&expression_id) {
            continue;
        }

        let mut possibilities = clause.possibilities.clone();
        if let Some(assertions) = possibilities.shift_remove(&expression_id) {
            possibilities.entry(non_nullsafe_id).or_default().extend(assertions);
        }

        *clause = Clause::new(
            possibilities,
            clause.condition_span,
            clause.span,
            Some(clause.wedge),
            Some(clause.reconcilable),
            Some(clause.generated),
        );
    }
}

fn add_null_equality_base_clauses<A>(
    expression: &Expression,
    formula: &mut Vec<Clause>,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
) where
    A: Arena,
{
    let base_ids = get_access_base_expressions(expression, artifacts)
        .into_iter()
        .filter_map(|base| assertion_context.get_expression_id(base))
        .map(|id| get_non_nullsafe_expression_id(id).unwrap_or(id))
        .collect::<Vec<_>>();

    if base_ids.is_empty() {
        return;
    }

    let mut modified = false;
    if let Some(expression_id) = assertion_context.get_expression_id(expression) {
        let non_nullsafe_id = get_non_nullsafe_expression_id(expression_id).unwrap_or(expression_id);
        for clause in formula.iter_mut() {
            let Some(expression_assertions) = clause
                .possibilities
                .get(&expression_id)
                .or_else(|| clause.possibilities.get(&non_nullsafe_id))
                .cloned()
            else {
                continue;
            };

            let mut possibilities = clause.possibilities.clone();
            possibilities.shift_remove(&expression_id);
            possibilities.entry(non_nullsafe_id).or_default().extend(expression_assertions);
            for base_id in &base_ids {
                let assertion = Assertion::IsType(TAtomic::Null);
                possibilities.entry(*base_id).or_default().insert(assertion.to_hash(), assertion);
            }

            *clause = Clause::new(
                possibilities,
                clause.condition_span,
                clause.span,
                Some(clause.wedge),
                Some(clause.reconcilable),
                Some(clause.generated),
            );
            modified = true;
        }
    }

    if modified {
        return;
    }

    let Some(template) = formula.first() else {
        return;
    };

    let condition_span = template.condition_span;
    let span = template.span;
    let placeholder =
        Word::from(format!("*nullsafe-{}-{}", expression.start_offset(), expression.end_offset()).as_str());
    let null = Assertion::IsType(TAtomic::Null);
    let mut possibilities = AssertionMap::from_iter([(placeholder, AssertionMap::from_iter([(null.to_hash(), null)]))]);
    for base_id in base_ids {
        let null = Assertion::IsType(TAtomic::Null);
        possibilities.entry(base_id).or_default().insert(null.to_hash(), null);
    }

    formula.clear();
    formula.push(Clause::new(possibilities, condition_span, span, Some(false), Some(true), Some(true)));
}

fn push_not_null_clause<A>(
    base: &Expression,
    formula: &mut Vec<Clause>,
    conditional_object_id: Span,
    creating_object_id: Span,
    assertion_context: AssertionContext<'_, '_, A>,
) where
    A: Arena,
{
    let Some(base_id) = assertion_context.get_expression_id(base) else {
        return;
    };

    if let Some(non_nullsafe_id) = get_non_nullsafe_expression_id(base_id) {
        push_not_null_clause_for_id(non_nullsafe_id, formula, conditional_object_id, creating_object_id);
    } else {
        push_not_null_clause_for_id(base_id, formula, conditional_object_id, creating_object_id);
    }
}

fn push_non_nullsafe_not_null_clause<A>(
    expression: &Expression,
    formula: &mut Vec<Clause>,
    conditional_object_id: Span,
    creating_object_id: Span,
    assertion_context: AssertionContext<'_, '_, A>,
) where
    A: Arena,
{
    let Some(expression_id) = assertion_context.get_expression_id(expression) else {
        return;
    };

    let Some(non_nullsafe_id) = get_non_nullsafe_expression_id(expression_id) else {
        return;
    };

    push_not_null_clause_for_id(non_nullsafe_id, formula, conditional_object_id, creating_object_id);
}

fn push_not_null_clause_for_id(
    base_id: Word,
    formula: &mut Vec<Clause>,
    conditional_object_id: Span,
    creating_object_id: Span,
) {
    push_assertion_clause_for_id(
        base_id,
        Assertion::IsNotType(TAtomic::Null),
        formula,
        conditional_object_id,
        creating_object_id,
    );
}

fn push_assertion_clause_for_id(
    base_id: Word,
    assertion: Assertion,
    formula: &mut Vec<Clause>,
    conditional_object_id: Span,
    creating_object_id: Span,
) {
    let assertion_hash = assertion.to_hash();

    if formula.iter().any(|clause| {
        clause.possibilities.len() == 1
            && clause
                .possibilities
                .get(&base_id)
                .is_some_and(|types| types.len() == 1 && types.contains_key(&assertion_hash))
    }) {
        return;
    }

    let mut clause_map = AssertionMap::default();
    let mut type_map = AssertionMap::default();
    type_map.insert(assertion_hash, assertion);
    clause_map.insert(base_id, type_map);

    formula.push(Clause::new(
        clause_map,
        conditional_object_id,
        creating_object_id,
        Some(false),
        Some(true),
        Some(true),
    ));
}

fn get_formula_from_assertions(
    conditional_object_id: Span,
    creating_object_id: Span,
    conditional: &Expression,
    anded_assertions: Vec<WordMap<AssertionSet>>,
    formula_size_threshold: u16,
) -> Option<Vec<Clause>> {
    let mut clauses = Vec::new();
    for assertions in anded_assertions {
        for (var_id, anded_types) in assertions {
            for orred_types in anded_types {
                let Some(first_type) = orred_types.first() else {
                    continue; // should not happen
                };

                let has_equality = first_type.has_equality();
                clauses.push(Clause::new(
                    {
                        let mut map = AssertionMap::default();
                        map.insert(
                            var_id,
                            orred_types.into_iter().map(|a| (a.to_hash(), a)).collect::<AssertionMap<_, _>>(),
                        );
                        map
                    },
                    conditional_object_id,
                    creating_object_id,
                    Some(false),
                    Some(true),
                    Some(has_equality),
                ));
            }
        }
    }

    // A condition known only through one-way bounds, like `$i < count($items)`, keeps its opaque clause too:
    // negating drops one-way bounds, and `!($i < count($items) && $ok)` must not read as `!$ok`.
    let exact = clauses
        .iter()
        .any(|clause| clause.possibilities.values().all(|assertions| assertions.values().all(Assertion::is_negatable)));
    if exact {
        return if clauses.len() > usize::from(formula_size_threshold) { None } else { Some(clauses) };
    }

    let conditional_span = conditional.span();
    let conditional_ref =
        Word::from(format!("*{}-{}", conditional_span.start.offset, conditional_span.end.offset).as_str());

    clauses.push(Clause::new(
        {
            let mut map = AssertionMap::default();
            map.insert(conditional_ref, AssertionMap::from_iter([(Assertion::Truthy.to_hash(), Assertion::Truthy)]));
            map
        },
        conditional_object_id,
        creating_object_id,
        None,
        None,
        None,
    ));

    if clauses.len() > usize::from(formula_size_threshold) { None } else { Some(clauses) }
}

pub fn negate_or_synthesize<A>(
    clauses: &[Clause],
    conditional: &Expression,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    algebra_thresholds: &AlgebraThresholds,
    formula_size_threshold: u16,
) -> Vec<Clause>
where
    A: Arena,
{
    let negated_clauses =
        if collect_conditional_assertions(conditional, true, artifacts, formula_size_threshold).is_empty() {
            negate_formula(clauses, algebra_thresholds)
        } else {
            get_base_formula(
                conditional.span(),
                conditional.span(),
                conditional,
                assertion_context,
                artifacts,
                algebra_thresholds,
                formula_size_threshold,
            )
            .and_then(|formula| negate_formula(&formula, algebra_thresholds))
        };

    match negated_clauses {
        Some(mut negated_clauses) => {
            normalize_array_key_clauses(&mut negated_clauses);
            if let Expression::Construct(Construct::Empty(empty)) = unwrap_expression(conditional) {
                add_access_base_clauses(
                    empty.value,
                    &mut negated_clauses,
                    conditional.span(),
                    conditional.span(),
                    assertion_context,
                    artifacts,
                );
            }

            if matches!(unwrap_expression(conditional), Expression::Binary(_) | Expression::UnaryPrefix(_)) {
                push_item_holder_clauses(
                    get_item_holders(conditional, false, assertion_context, artifacts),
                    &mut negated_clauses,
                    conditional.span(),
                );
            }

            add_conditional_assertion_clauses(
                conditional,
                false,
                &mut negated_clauses,
                conditional.span(),
                conditional.span(),
                artifacts,
                formula_size_threshold,
            );

            let condition_span = unwrap_expression(conditional).span();
            if let Some(changed_members) = artifacts
                .members_changed_by_right_operand
                .get(&(condition_span.start_offset(), condition_span.end_offset()))
            {
                negated_clauses.retain(|clause| !clause.possibilities.keys().any(|id| changed_members.contains(id)));
            }

            negated_clauses
        }
        None => match get_formula(
            conditional.span(),
            conditional.span(),
            &Expression::UnaryPrefix(UnaryPrefix {
                operator: UnaryPrefixOperator::Not(conditional.span()),
                operand: assertion_context.arena.alloc(conditional.clone()),
            }),
            assertion_context,
            artifacts,
            algebra_thresholds,
            formula_size_threshold,
        ) {
            Some(synthesized_clauses) => synthesized_clauses,
            None => {
                // If we cannot negate the formula, we return an empty vector
                // This is a fallback, and it should not happen in normal cases
                vec![Clause::new(
                    AssertionMap::default(),
                    conditional.span(),
                    conditional.span(),
                    Some(true),
                    None,
                    None,
                )]
            }
        },
    }
}

#[inline]
fn handle_binary_or_operation<A>(
    conditional_object_id: Span,
    left: &Expression,
    right: &Expression,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    algebra_thresholds: &AlgebraThresholds,
    formula_size_threshold: u16,
) -> Option<Vec<Clause>>
where
    A: Arena,
{
    let mut operands = vec![(left, right)];
    let mut innermost = left;
    while let Expression::Binary(binary) = unwrap_expression(innermost)
        && matches!(binary.operator, BinaryOperator::Or(_) | BinaryOperator::LowOr(_))
    {
        operands.push((binary.lhs, binary.rhs));
        innermost = binary.lhs;
    }

    let mut clauses = get_base_formula(
        conditional_object_id,
        innermost.span(),
        innermost,
        assertion_context,
        artifacts,
        algebra_thresholds,
        formula_size_threshold,
    )?;

    let mut holders = get_item_holders(innermost, true, assertion_context, artifacts);
    for (left, right) in operands.into_iter().rev() {
        if matches!(unwrap_expression(right), Expression::Literal(Literal::False(_) | Literal::Null(_))) {
            continue;
        }

        forget_overwritten_assertions(left, right, &mut clauses, artifacts);

        let right_clauses = get_base_formula(
            conditional_object_id,
            right.span(),
            right,
            assertion_context,
            artifacts,
            algebra_thresholds,
            formula_size_threshold,
        )?;

        clauses = disjoin_clauses(clauses, right_clauses, conditional_object_id, algebra_thresholds);
        if clauses.len() > usize::from(formula_size_threshold) {
            return None;
        }

        holders = shared_holders(holders, &get_item_holders(right, true, assertion_context, artifacts));
    }

    push_item_holder_clauses(holders, &mut clauses, conditional_object_id);

    Some(clauses)
}

fn get_item_holders<A>(
    expression: &Expression,
    when_true: bool,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
) -> WordSet
where
    A: Arena,
{
    let holders_of = |expression| get_item_holders(expression, when_true, assertion_context, artifacts);
    let found_items = match unwrap_expression(expression) {
        Expression::Construct(Construct::Isset(isset)) if when_true => isset.values.iter().copied().collect(),
        Expression::Construct(Construct::Empty(empty)) if !when_true => vec![empty.value],
        Expression::UnaryPrefix(unary) if unary.operator.is_not() => {
            return get_item_holders(unary.operand, !when_true, assertion_context, artifacts);
        }
        Expression::Binary(binary) => {
            return match binary.operator {
                BinaryOperator::And(_)
                | BinaryOperator::LowAnd(_)
                | BinaryOperator::Or(_)
                | BinaryOperator::LowOr(_) => {
                    let (mut left, right) = (holders_of(binary.lhs), holders_of(binary.rhs));
                    if when_true == matches!(binary.operator, BinaryOperator::And(_) | BinaryOperator::LowAnd(_)) {
                        left.extend(right);

                        left
                    } else {
                        shared_holders(left, &right)
                    }
                }
                BinaryOperator::Equal(_) | BinaryOperator::Identical(_)
                    if binary.lhs.is_true()
                        || artifacts.get_expression_type(binary.lhs).is_some_and(TUnion::is_true) =>
                {
                    holders_of(binary.rhs)
                }
                _ => WordSet::default(),
            };
        }
        _ => return WordSet::default(),
    };

    let mut holders = WordSet::default();
    for mut item in found_items {
        while let Expression::ArrayAccess(access) = unwrap_expression(item) {
            item = access.array;
            if artifacts.get_expression_type(item).is_some_and(|ty| {
                ty.types.iter().any(TAtomic::is_array)
                    && ty.types.iter().all(|atomic| atomic.is_array() || atomic.is_null())
            }) {
                holders.extend(assertion_context.get_expression_id(item));
            }
        }
    }

    holders
}

fn shared_holders(mut left: WordSet, right: &WordSet) -> WordSet {
    left.retain(|id| right.contains(id));

    left
}

fn push_item_holder_clauses(holders: WordSet, clauses: &mut Vec<Clause>, condition_span: Span) {
    for holder in holders {
        push_assertion_clause_for_id(
            holder,
            Assertion::NonEmptyCountable(false),
            clauses,
            condition_span,
            condition_span,
        );
    }
}

fn normalize_array_key_clauses(clauses: &mut [Clause]) {
    for clause in clauses {
        if clause.wedge || !clause.reconcilable || clause.possibilities.len() != 2 {
            continue;
        }

        let replacement = clause.possibilities.iter().find_map(|(root, assertions)| {
            if assertions.len() != 1 {
                return None;
            }

            let Assertion::DoesNotHaveArrayKey(key) = assertions.values().next()? else {
                return None;
            };

            clause.possibilities.iter().find_map(|(access, assertions)| {
                let suffix = access.as_bytes().strip_prefix(root.as_bytes())?;
                if path_part_count(suffix) != 3 {
                    return None;
                }

                let index = suffix.strip_prefix(b"[")?.strip_suffix(b"]")?;

                (resolve_literal_array_key(index) == Some(*key)).then(|| (*access, assertions.clone()))
            })
        });

        if let Some((access, mut assertions)) = replacement {
            assertions.insert(Assertion::ArrayKeyDoesNotExist.to_hash(), Assertion::ArrayKeyDoesNotExist);
            *clause = Clause::new(
                AssertionMap::from_iter([(access, assertions)]),
                clause.condition_span,
                clause.span,
                Some(clause.wedge),
                Some(clause.reconcilable),
                Some(clause.generated),
            );
        }
    }
}

#[inline]
fn handle_binary_and_operation<A>(
    conditional_object_id: Span,
    left: &Expression,
    right: &Expression,
    assertion_context: AssertionContext<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    algebra_thresholds: &AlgebraThresholds,
    formula_size_threshold: u16,
) -> Option<Vec<Clause>>
where
    A: Arena,
{
    let mut clauses = get_base_formula(
        conditional_object_id,
        left.span(),
        left,
        assertion_context,
        artifacts,
        algebra_thresholds,
        formula_size_threshold,
    )?;

    forget_overwritten_assertions(left, right, &mut clauses, artifacts);

    clauses.extend(get_base_formula(
        conditional_object_id,
        right.span(),
        right,
        assertion_context,
        artifacts,
        algebra_thresholds,
        formula_size_threshold,
    )?);

    if clauses.len() > usize::from(formula_size_threshold) { None } else { Some(clauses) }
}

fn forget_overwritten_assertions(
    left: &Expression,
    right: &Expression,
    clauses: &mut [Clause],
    artifacts: &AnalysisArtifacts,
) {
    let Some(assigned_types) = artifacts.short_circuit_assignment_types.get(&(left.start_offset(), right.end_offset()))
    else {
        return;
    };

    for clause in clauses {
        if !clause.possibilities.iter().any(|(variable, assertions)| {
            assigned_types.when_true.keys().chain(assigned_types.when_false.keys()).any(|assigned| {
                var_has_root(*variable, *assigned)
                    || assertions.values().any(|assertion| {
                        assertion.referenced_variable().is_some_and(|referenced| var_has_root(referenced, *assigned))
                    })
            })
        }) {
            continue;
        }

        let variable = word(format!("*{}-{}-{}", clause.span.start_offset(), clause.span.end_offset(), clause.hash));
        *clause = Clause::new(
            AssertionMap::from_iter([(
                variable,
                AssertionMap::from_iter([(Assertion::Truthy.to_hash(), Assertion::Truthy)]),
            )]),
            clause.condition_span,
            clause.span,
            Some(false),
            Some(true),
            Some(false),
        );
    }
}

pub fn remove_clauses_with_mixed_variables(
    clauses: Vec<Clause>,
    mut mixed_var_ids: Vec<Word>,
    cond_object_id: Span,
) -> Vec<Clause> {
    clauses
        .into_iter()
        .map(|c| {
            mixed_var_ids.retain(|id| !c.possibilities.contains_key(id));

            if c.possibilities.keys().cartesian_product(&mixed_var_ids).any(|(key, id)| var_has_root(*key, *id)) {
                return Clause::new(AssertionMap::default(), cond_object_id, cond_object_id, Some(true), None, None);
            }

            c
        })
        .collect::<Vec<Clause>>()
}

/// Whether every array access in `expression` reads from an array, so asserting on its value cannot narrow a
/// base that is not one, as `5['k'] ?? ''` is `''`.
fn has_only_array_bases(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> bool {
    match unwrap_expression(expression) {
        Expression::ArrayAccess(access) => {
            artifacts.get_expression_type(access.array).is_some_and(TUnion::is_array)
                && has_only_array_bases(access.array, artifacts)
        }
        _ => true,
    }
}

fn get_int_or_string_literal(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> Option<TAtomic> {
    let expression_type = artifacts.get_expression_type(expression)?;
    let atomic = expression_type.is_single().then(|| expression_type.get_single())?;

    matches!(atomic, TAtomic::Scalar(scalar) if scalar.is_literal_int() || scalar.is_known_literal_string())
        .then(|| atomic.clone())
}

fn is_always_truthy_expression(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> bool {
    artifacts.get_expression_type(expression).is_some_and(TUnion::is_always_truthy)
}

fn is_always_falsy_expression(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> bool {
    match artifacts.get_expression_type(expression) {
        Some(expression_type) => expression_type.is_always_falsy(),
        None => matches!(unwrap_expression(expression), Expression::Literal(Literal::False(_) | Literal::Null(_))),
    }
}

#[cfg(test)]
mod tests {
    use mago_codex::assertion::Assertion;
    use mago_word::WordMap;
    use mago_word::word;

    use super::disjoin_conditional_assertions;

    #[test]
    fn conditional_assertion_disjunction_respects_formula_size_threshold() {
        let range = word("$range");
        let shared = word("$shared");
        let left = WordMap::from_iter([
            (range, vec![vec![Assertion::IsGreaterThan(0)], vec![Assertion::IsLessThan(10)]]),
            (shared, vec![vec![Assertion::IsGreaterThan(5)]]),
            (word("$left_only"), vec![vec![Assertion::Truthy]]),
        ]);
        let right = WordMap::from_iter([
            (range, vec![vec![Assertion::IsGreaterThan(20)], vec![Assertion::IsLessThan(30)]]),
            (shared, vec![vec![Assertion::IsGreaterThan(15)]]),
            (word("$right_only"), vec![vec![Assertion::Truthy]]),
        ]);
        let shared_assertions = vec![vec![Assertion::IsGreaterThan(5), Assertion::IsGreaterThan(15)]];

        let mut at_limit = left.clone();
        disjoin_conditional_assertions(&mut at_limit, right.clone(), 4);
        assert_eq!(
            at_limit,
            WordMap::from_iter([
                (
                    range,
                    vec![
                        vec![Assertion::IsGreaterThan(0), Assertion::IsGreaterThan(20)],
                        vec![Assertion::IsGreaterThan(0), Assertion::IsLessThan(30)],
                        vec![Assertion::IsLessThan(10), Assertion::IsGreaterThan(20)],
                        vec![Assertion::IsLessThan(10), Assertion::IsLessThan(30)],
                    ],
                ),
                (shared, shared_assertions.clone()),
            ]),
        );

        let mut over_limit = left;
        disjoin_conditional_assertions(&mut over_limit, right, 3);
        assert_eq!(over_limit, WordMap::from_iter([(shared, shared_assertions)]));
    }
}
