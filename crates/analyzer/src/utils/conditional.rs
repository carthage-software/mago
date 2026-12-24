use mago_allocator::Arena;
use std::cell::RefCell;
use std::rc::Rc;

use mago_algebra::AssertionMap;
use mago_algebra::assertion_set::AssertionSet;
use mago_codex::assertion::Assertion;
use mago_codex::ttype::TType;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Expression;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::assertion::get_class_type_relations;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::scope::conditional_scope::IfConditionalScope;
use crate::context::scope::if_scope::IfScope;
use crate::context::utils::inherit_too_wide_thrown_exceptions;
use crate::context::utils::merge_older_assignments;
use crate::context::utils::merge_older_ids;
use crate::error::AnalysisError;
use crate::reconciler::reconcile_keyed_types;
use crate::utils::docblock::docblock_variant;
use crate::utils::expression::get_cleared_members;

pub(crate) fn analyze<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    outer_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    if_scope: &mut IfScope,
    condition: &Expression<'arena>,
    check_for_paradoxes: bool,
) -> Result<IfConditionalScope<'ctx>, AnalysisError>
where
    A: Arena,
{
    if !if_scope.negated_clauses.is_empty() {
        let mut changed_var_ids = WordSet::default();

        let unapplied_negated_types = if_scope
            .negated_types
            .iter()
            .filter_map(|(variable_id, assertions)| {
                let applied = if_scope.applied_negated_type_counts.get(variable_id).copied().unwrap_or(0);
                let unapplied = assertions.len().saturating_sub(applied);

                (unapplied > 0).then(|| (*variable_id, assertions[..unapplied].to_vec()))
            })
            .collect::<AssertionMap<Word, AssertionSet>>();

        if !unapplied_negated_types.is_empty() {
            let mut tmp_context = outer_context.clone();

            reconcile_keyed_types(
                context,
                &unapplied_negated_types,
                AssertionMap::default(),
                &mut tmp_context,
                &mut changed_var_ids,
                &WordSet::default(),
                &condition.span(),
                check_for_paradoxes,
                false,
            );

            if !changed_var_ids.is_empty() {
                *outer_context = tmp_context;
            }
        }

        if_scope.applied_negated_type_counts =
            if_scope.negated_types.iter().map(|(variable_id, assertions)| (*variable_id, assertions.len())).collect();
    }

    let externally_applied_if_cond_expr = get_definitely_evaluated_expression_after_if(condition);
    let internally_applied_if_cond_expr = get_definitely_evaluated_expression_inside_if(condition);
    let externally_applied_context = outer_context;

    let pre_condition_locals = externally_applied_context.locals.clone();
    let pre_referenced_var_ids = std::mem::take(&mut externally_applied_context.conditionally_referenced_variable_ids);
    let pre_assigned_var_ids = std::mem::take(&mut externally_applied_context.assigned_variable_ids);

    let must_reanalyze_full_condition = expressions_differ(internally_applied_if_cond_expr, condition)
        || expressions_differ(externally_applied_if_cond_expr, condition);
    let if_body_context = must_reanalyze_full_condition.then(|| externally_applied_context.clone());

    let was_inside_conditional = externally_applied_context.flags.inside_conditional();

    // When the second pass below runs it re-covers everything this pass touches, so record and
    // discard this pass's diagnostics to avoid reporting them twice; its type/data-flow effects
    // are kept regardless.
    externally_applied_context.flags.set_inside_conditional(true);
    let tmp_if_body_context = std::mem::take(&mut externally_applied_context.if_body_context);
    if must_reanalyze_full_condition {
        context.collector.start_recording();
    }
    let first_condition = if must_reanalyze_full_condition { externally_applied_if_cond_expr } else { condition };
    first_condition.analyze(context, externally_applied_context, artifacts)?;
    if must_reanalyze_full_condition {
        context.collector.finish_recording();
    }
    externally_applied_context.if_body_context = tmp_if_body_context;

    let first_cond_assigned_var_ids = externally_applied_context.assigned_variable_ids.clone();
    let first_cond_referenced_var_ids = externally_applied_context.conditionally_referenced_variable_ids.clone();

    merge_older_assignments(&mut externally_applied_context.assigned_variable_ids, pre_assigned_var_ids);
    merge_older_ids(&mut externally_applied_context.conditionally_referenced_variable_ids, pre_referenced_var_ids);
    externally_applied_context.flags.set_inside_conditional(was_inside_conditional);

    let if_body_context = if_body_context.unwrap_or_else(|| externally_applied_context.clone());
    let mut post_if_context = externally_applied_context.clone();
    let mut conditionally_referenced_variable_ids;
    let assigned_in_conditional_variable_ids;
    let newish_var_ids;
    let collect_newish_var_ids = |locals: &WordMap<Rc<TUnion>>, referenced: &WordSet, assigned: &WordMap<u32>| {
        locals
            .keys()
            .filter(|k| {
                !pre_condition_locals.contains_key(*k) && !referenced.contains(*k) && !assigned.contains_key(*k)
            })
            .copied()
            .collect::<WordSet>()
    };
    let mut if_body_context = if must_reanalyze_full_condition {
        let mut if_body_context = if_body_context;
        let tmp_if_body_context_nested = if_body_context.if_body_context.take();
        let mut if_conditional_context = if_body_context.clone();
        if_conditional_context.if_body_context = Some(Rc::new(RefCell::new(if_body_context)));
        if_conditional_context.assigned_variable_ids = WordMap::default();
        if_conditional_context.conditionally_referenced_variable_ids.clear();

        let was_inside_conditional = if_conditional_context.flags.inside_conditional();
        if_conditional_context.flags.set_inside_conditional(true);
        condition.analyze(context, &mut if_conditional_context, artifacts)?;
        if_conditional_context.flags.set_inside_conditional(was_inside_conditional);
        inherit_too_wide_thrown_exceptions(context, externally_applied_context, &if_conditional_context);

        for target_context in [&mut post_if_context, &mut *externally_applied_context] {
            // A call in the rest of the condition may clear a member the definitely evaluated part narrowed.
            for cleared_member in get_cleared_members(&target_context.locals, &if_conditional_context.locals) {
                target_context.locals.remove(&cleared_member);
            }

            target_context.stable_method_calls.clone_from(&if_conditional_context.stable_method_calls);
            target_context.stable_method_call_assertions.retain(|method_call, assertions| {
                if_conditional_context
                    .stable_method_call_assertions
                    .get(method_call)
                    .is_some_and(|current| assertions.iter().all(|clause| current.contains(clause)))
            });
        }

        for variable_id in if_conditional_context.assigned_variable_ids.keys() {
            let Some(variable_type) = if_conditional_context.locals.get(variable_id) else {
                continue;
            };

            if post_if_context.locals.contains_key(variable_id) {
                post_if_context.locals.insert(*variable_id, Rc::clone(variable_type));
                externally_applied_context.locals.insert(*variable_id, Rc::clone(variable_type));
            } else if if_conditional_context.possibly_undefined_variable_ids.contains(variable_id) {
                post_if_context.locals.insert(*variable_id, Rc::clone(variable_type));
                post_if_context.possibly_undefined_variable_ids.insert(*variable_id);
            }
        }

        merge_older_ids(
            &mut if_conditional_context.conditionally_referenced_variable_ids,
            first_cond_referenced_var_ids,
        );
        merge_older_assignments(&mut if_conditional_context.assigned_variable_ids, first_cond_assigned_var_ids);

        conditionally_referenced_variable_ids = if_conditional_context.conditionally_referenced_variable_ids.clone();
        assigned_in_conditional_variable_ids = if_conditional_context.assigned_variable_ids.clone();

        newish_var_ids = collect_newish_var_ids(
            &if_conditional_context.locals,
            &conditionally_referenced_variable_ids,
            &assigned_in_conditional_variable_ids,
        );

        let mut if_body_context = {
            // SAFETY: We set this field above.
            let rc = unsafe { if_conditional_context.if_body_context.unwrap_unchecked() };
            // SAFETY: The Rc has a strong count of one.
            let ref_cell = unsafe { Rc::try_unwrap(rc).unwrap_unchecked() };
            ref_cell.into_inner()
        };
        if_body_context.if_body_context = tmp_if_body_context_nested;
        if_body_context
            .definitely_initialized_properties
            .extend(externally_applied_context.definitely_initialized_properties.iter().copied());
        if_body_context
    } else {
        conditionally_referenced_variable_ids = first_cond_referenced_var_ids;
        assigned_in_conditional_variable_ids = first_cond_assigned_var_ids;
        newish_var_ids = collect_newish_var_ids(
            &if_body_context.locals,
            &conditionally_referenced_variable_ids,
            &assigned_in_conditional_variable_ids,
        );
        if_body_context
    };

    if check_for_paradoxes && let Some(condition_type) = artifacts.get_rc_expression_type(condition) {
        handle_paradoxical_condition(context, condition, condition_type);
    }

    conditionally_referenced_variable_ids.retain(|k| !assigned_in_conditional_variable_ids.contains_key(k));
    conditionally_referenced_variable_ids.extend(newish_var_ids);

    let condition_span = condition.span();
    let condition_range = (condition_span.start_offset(), condition_span.end_offset());
    if let Some(assertions) = artifacts.if_true_assertions.get(&condition_range) {
        for (key, assertion_set) in assertions {
            if key.as_bytes().ends_with(b"()") {
                if_body_context.active_method_call_assertions.entry(*key).or_default().extend(assertion_set.clone());
            }
        }
    }

    if let Some(assertions) = artifacts.true_branch_only_assertions.get(&condition_range) {
        let mut var_assertions: AssertionMap<Word, Vec<Vec<Assertion>>> = AssertionMap::default();
        for (key, assertion_set) in assertions {
            var_assertions.entry(*key).or_default().extend(assertion_set.clone());
        }

        if !var_assertions.is_empty() {
            let mut changed_var_ids = WordSet::default();
            reconcile_keyed_types(
                context,
                &var_assertions,
                AssertionMap::default(),
                &mut if_body_context,
                &mut changed_var_ids,
                &WordSet::default(),
                &condition_span,
                false,
                false,
            );
        }
    }

    for (source, target) in
        get_class_type_relations(condition, context.get_assertion_context_from_block(&if_body_context))
    {
        if_body_context.add_class_type_relation(source, target);
    }

    Ok(IfConditionalScope {
        if_body_context,
        post_if_context,
        conditionally_referenced_variable_ids,
        assigned_in_conditional_variable_ids,
        pre_condition_locals,
    })
}

#[inline]
fn expressions_differ(left: &Expression<'_>, right: &Expression<'_>) -> bool {
    let left = left.unparenthesized();
    let right = right.unparenthesized();

    !std::ptr::eq(left, right) && left != right
}

fn get_definitely_evaluated_expression_after_if<'ast, 'arena>(
    condition: &'ast Expression<'arena>,
) -> &'ast Expression<'arena> {
    match &condition {
        Expression::Parenthesized(p) => {
            return get_definitely_evaluated_expression_after_if(p.expression);
        }
        Expression::Binary(binary) => {
            if let BinaryOperator::Or(_)
            | BinaryOperator::LowOr(_)
            | BinaryOperator::And(_)
            | BinaryOperator::LowAnd(_) = binary.operator
            {
                return get_definitely_evaluated_expression_after_if(binary.lhs);
            }

            return condition;
        }
        Expression::UnaryPrefix(unary) => {
            if let UnaryPrefixOperator::Not(_) = unary.operator {
                let inner_expression = get_definitely_evaluated_expression_inside_if(unary.operand);

                if expressions_differ(inner_expression, unary.operand) {
                    return inner_expression;
                }
            }
        }
        _ => {}
    }

    condition
}

fn get_definitely_evaluated_expression_inside_if<'ast, 'arena>(
    condition: &'ast Expression<'arena>,
) -> &'ast Expression<'arena> {
    match &condition {
        Expression::Parenthesized(p) => {
            return get_definitely_evaluated_expression_inside_if(p.expression);
        }
        Expression::Binary(binary) => {
            if let BinaryOperator::Or(_) | BinaryOperator::LowOr(_) = binary.operator {
                return get_definitely_evaluated_expression_inside_if(binary.lhs);
            }

            return condition;
        }
        Expression::UnaryPrefix(unary) => {
            if let UnaryPrefixOperator::Not(_) = unary.operator {
                let inner_expression = get_definitely_evaluated_expression_inside_if(unary.operand);

                if expressions_differ(inner_expression, unary.operand) {
                    return inner_expression;
                }
            }
        }
        _ => {}
    }

    condition
}

pub fn handle_paradoxical_condition<T, A>(context: &mut Context<'_, '_, A>, expression: &T, expression_type: &TUnion)
where
    T: HasSpan,
    A: Arena,
{
    if expression_type.is_always_falsy() {
        let type_id = expression_type.get_id();
        let (code, issue) = docblock_variant(
            IssueCode::ImpossibleCondition,
            Issue::warning(format!(
                "This condition (type `{type_id}`) will always evaluate to false."
            ))
            .with_annotation(
                Annotation::primary(expression.span())
                    .with_message(format!("Expression of type `{type_id}` is always falsy")),
            )
            .with_note(
                "Because this condition is always false, the code block it controls will never be executed."
            )
            .with_help(
                "Check the logic of this expression. If the code block is intended to be unreachable, consider removing it. Otherwise, revise the condition.",
            ),
            expression_type.from_docblock(),
        );
        context.collector.report_with_code(code, issue);
    } else if expression_type.is_always_truthy() {
        let type_id = expression_type.get_id();
        let (code, issue) = docblock_variant(
            IssueCode::RedundantCondition,
            Issue::warning(format!(
                "This condition (type `{type_id}`) will always evaluate to true."
            ))
            .with_annotation(
                Annotation::primary(expression.span())
                    .with_message(format!("Expression of type `{type_id}` is always truthy")),
            )
            .with_note(
                "Because this condition is always true, the code block it controls will always execute if this part of the code is reached."
            ).with_note(
                "The explicit condition might be redundant."
            )
            .with_help(
                "Consider simplifying or removing the conditional check if the guarded code should always execute, or verify the expression's logic if a conditional check is truly needed.",
            ),
            expression_type.from_docblock(),
        );
        context.collector.report_with_code(code, issue);
    }
}
