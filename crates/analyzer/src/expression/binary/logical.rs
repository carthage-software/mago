use mago_allocator::Arena;
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use foldhash::HashSet;

use mago_algebra::find_satisfying_assignments;
use mago_algebra::find_satisfying_assignments_iter;
use mago_algebra::saturate_clauses;
use mago_algebra::saturate_shared_clauses;
use mago_bytes::BytesDisplay;
use mago_codex::assertion::Assertion;
use mago_codex::ttype::combine_union_types_rc;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_bool;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_true;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Expression;
use mago_text_edit::Safety;
use mago_text_edit::TextEdit;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::ShortCircuitAssignmentTypes;
use crate::assertion::get_class_type_relations;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::utils::inherit_too_wide_thrown_exceptions;
use crate::context::utils::merge_older_assignments;
use crate::context::utils::merge_older_ids;
use crate::error::AnalysisError;
use crate::expression::binary::analyze_operands;
use crate::formula::get_formula;
use crate::formula::negate_or_synthesize;
use crate::reconciler;
use crate::utils::docblock::docblock_variant;
use crate::utils::expression::expression_has_observable_side_effect;
use crate::utils::expression::get_cleared_members;
use crate::utils::expression::uses_variable_as_offset;
use crate::utils::misc::unwrap_expression;
use crate::utils::symbol_existence::extract_function_constant_existence;

/// Merges variables assigned by a short-circuiting right-hand side back into the
/// enclosing context.
fn merge_short_circuited_assignments<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    left_locals: &WordMap<Rc<TUnion>>,
    right_locals: &WordMap<Rc<TUnion>>,
    right_assigned_var_ids: &WordMap<u32>,
) where
    A: Arena,
{
    for var_id in right_assigned_var_ids.keys() {
        let Some(right_type) = right_locals.get(var_id) else {
            continue;
        };

        let Some(left_type) = left_locals.get(var_id) else {
            if var_id.as_bytes().iter().any(|byte| matches!(byte, b'[' | b'-' | b':')) {
                block_context.locals.remove(var_id);
            } else if block_context.if_body_context.is_none() {
                if block_context.flags.inside_conditional() || block_context.flags.inside_loop_expressions() {
                    block_context.locals.insert(*var_id, Rc::clone(right_type));
                } else {
                    let mut right_type = (**right_type).clone();
                    right_type.set_possibly_undefined(true, None);
                    block_context.locals.insert(*var_id, Rc::new(right_type));
                    block_context.possibly_undefined_variable_ids.insert(*var_id);
                }
            }

            continue;
        };

        block_context.locals.insert(
            *var_id,
            combine_union_types_rc(left_type, right_type, context.codebase, context.settings.combiner_options()),
        );
    }
}

/// A call in the right operand may change the members the left operand narrowed: when it clears
/// a property, element or static member, the narrowing no longer holds after the expression.
fn forget_members_cleared_by_right_operand<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    binary: &Binary<'_>,
    left_block_context: &BlockContext<'ctx>,
    right_block_context: &BlockContext<'ctx>,
) where
    A: Arena,
{
    let right_never_returns = right_block_context.flags.has_returned()
        || artifacts.get_expression_type(binary.rhs).is_some_and(TUnion::is_never);
    if right_never_returns && !block_context.flags.inside_try() {
        return;
    }

    let cleared_members = get_cleared_members(&left_block_context.locals, &right_block_context.locals);
    if let Some(if_body_context) = &block_context.if_body_context {
        if_body_context.borrow_mut().locals.retain(|variable_id, _| !cleared_members.contains(variable_id));
    }

    let mut changed_members: WordSet = cleared_members.iter().copied().collect();
    for operand in [binary.lhs, binary.rhs] {
        let span = unwrap_expression(operand).span();
        if let Some(members) = artifacts.members_changed_by_right_operand.get(&(span.start_offset(), span.end_offset()))
        {
            changed_members
                .extend(members.iter().filter(|member| !right_block_context.locals.contains_key(*member)).copied());
        }
    }

    let binary_range = (binary.span().start_offset(), binary.span().end_offset());
    if changed_members.is_empty() {
        artifacts.members_changed_by_right_operand.remove(&binary_range);
    } else {
        artifacts.members_changed_by_right_operand.insert(binary_range, changed_members);
    }

    block_context.forget_members(context, cleared_members);

    for (variable_id, right_type) in &right_block_context.locals {
        if variable_id.is_access_path()
            && let Some(known_type) = block_context.locals.get_mut(variable_id)
            && known_type != right_type
            && !union_comparator::is_contained(context.codebase, right_type, known_type)
        {
            *known_type =
                combine_union_types_rc(known_type, right_type, context.codebase, context.settings.combiner_options());
            block_context.remove_variable_from_conflicting_clauses(context, *variable_id, None);
        }
    }

    reconciler::remember_method_results(context, block_context, right_block_context.locals.keys().copied());
}

fn get_short_circuit_branch_types<'ctx, A>(
    binary: &Binary<'_>,
    when_true: bool,
    context: &mut Context<'ctx, '_, A>,
    artifacts: &AnalysisArtifacts,
    left_locals: &WordMap<Rc<TUnion>>,
    right_context: &BlockContext<'ctx>,
    assigned_variables: &WordMap<u32>,
) -> WordMap<Rc<TUnion>>
where
    A: Arena,
{
    let rhs_type = artifacts.get_expression_type(binary.rhs);
    let right_is_unreachable =
        rhs_type.is_some_and(|ty| if when_true { ty.is_always_falsy() } else { ty.is_always_truthy() });

    if right_is_unreachable {
        return assigned_variables.keys().filter_map(|id| left_locals.get(id).map(|ty| (*id, Rc::clone(ty)))).collect();
    }

    let right_context =
        reconcile_short_circuit_context(binary, when_true, context, artifacts, Cow::Borrowed(right_context));

    assigned_variables
        .keys()
        .filter_map(|id| {
            let left_type = left_locals.get(id)?;
            let mut combined = combine_union_types_rc(
                left_type,
                right_context.locals.get(id)?,
                context.codebase,
                context.settings.combiner_options(),
            );

            if left_type.possibly_undefined() {
                Rc::make_mut(&mut combined).set_possibly_undefined(true, None);
            }

            Some((*id, combined))
        })
        .collect()
}

fn reconcile_short_circuit_context<'ctx, 'source, A>(
    binary: &Binary<'_>,
    when_true: bool,
    context: &mut Context<'ctx, '_, A>,
    artifacts: &AnalysisArtifacts,
    mut right_context: Cow<'source, BlockContext<'ctx>>,
) -> Cow<'source, BlockContext<'ctx>>
where
    A: Arena,
{
    let mut clauses = get_formula(
        binary.rhs.span(),
        binary.rhs.span(),
        binary.rhs,
        context.get_assertion_context_from_block(&right_context),
        artifacts,
        &context.settings.algebra_thresholds(),
        context.settings.formula_size_threshold,
    )
    .unwrap_or_default();

    if !when_true {
        clauses = negate_or_synthesize(
            &clauses,
            binary.rhs,
            context.get_assertion_context_from_block(&right_context),
            artifacts,
            &context.settings.algebra_thresholds(),
            context.settings.formula_size_threshold,
        );
    }

    let (assertions, active_assertions) = find_satisfying_assignments(&clauses, None, &mut WordSet::default());

    if !assertions.is_empty() {
        reconciler::reconcile_keyed_types(
            context,
            &assertions,
            active_assertions,
            right_context.to_mut(),
            &mut WordSet::default(),
            &WordSet::default(),
            &binary.rhs.span(),
            false,
            false,
        );
    }

    right_context
}

#[inline]
/// After `$a || throw` the code only goes on when `$a` was true; after `$a && throw`, when it was false.
fn narrow_after_finishing_left_operand<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &AnalysisArtifacts,
    left: &Expression<'_>,
    left_is_true: bool,
) where
    A: Arena,
{
    let Some(clauses) = get_formula(
        left.span(),
        left.span(),
        left,
        context.get_assertion_context_from_block(block_context),
        artifacts,
        &context.settings.algebra_thresholds(),
        context.settings.formula_size_threshold,
    ) else {
        return;
    };

    let clauses = if left_is_true {
        clauses
    } else {
        negate_or_synthesize(
            &clauses,
            left,
            context.get_assertion_context_from_block(block_context),
            artifacts,
            &context.settings.algebra_thresholds(),
            context.settings.formula_size_threshold,
        )
    };

    let (truths, active_truths) = find_satisfying_assignments(&clauses, None, &mut WordSet::default());
    block_context.clauses = saturate_shared_clauses(
        block_context.clauses.iter().cloned().chain(clauses.into_iter().map(Rc::new)),
        &context.settings.algebra_thresholds(),
    );

    if truths.is_empty() {
        return;
    }

    let mut changed_variable_ids = WordSet::default();
    reconciler::reconcile_keyed_types(
        context,
        &truths,
        active_truths,
        block_context,
        &mut changed_variable_ids,
        &WordSet::default(),
        &left.span(),
        false,
        false,
    );
}

pub fn analyze_logical_and_operation<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let true_context = block_context.logical_and_true_context.take();
    let left_true_context = is_logical_and_operation(binary.lhs).then(|| Rc::new(RefCell::new(None)));
    let mut left_block_context = Box::new(block_context.clone());
    let pre_referenced_var_ids = left_block_context.conditionally_referenced_variable_ids.clone();
    let pre_assigned_var_ids = left_block_context.assigned_variable_ids.clone();
    let pre_conflicting_clause_vars = left_block_context.parent_conflicting_clause_variables.clone();
    left_block_context.conditionally_referenced_variable_ids.clear();
    left_block_context.assigned_variable_ids.clear();
    left_block_context.parent_conflicting_clause_variables.clear();
    left_block_context.reconciled_expression_clauses = Vec::new();

    left_block_context.logical_and_true_context.clone_from(&left_true_context);
    let left_was_inside_general_use = left_block_context.flags.inside_general_use();
    left_block_context.flags.set_inside_general_use(true);
    binary.lhs.analyze(context, &mut left_block_context, artifacts)?;

    analyze_logical_and_after_left(
        binary,
        context,
        block_context,
        artifacts,
        true_context,
        left_true_context,
        *left_block_context,
        pre_referenced_var_ids,
        pre_assigned_var_ids,
        pre_conflicting_clause_vars,
        left_was_inside_general_use,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn analyze_logical_and_after_left<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    true_context: Option<Rc<RefCell<Option<BlockContext<'ctx>>>>>,
    left_true_context: Option<Rc<RefCell<Option<BlockContext<'ctx>>>>>,
    mut left_block_context: BlockContext<'ctx>,
    pre_referenced_var_ids: WordSet,
    pre_assigned_var_ids: WordMap<u32>,
    pre_conflicting_clause_vars: WordSet,
    left_was_inside_general_use: bool,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    left_block_context.logical_and_true_context = None;
    left_block_context.flags.set_inside_general_use(left_was_inside_general_use);

    extract_function_constant_existence(binary.lhs, artifacts, &mut left_block_context, false);

    let lhs_type = match artifacts.get_rc_expression_type(&binary.lhs).cloned() {
        Some(lhs_type) => {
            check_logical_operand(context, binary.lhs, &lhs_type, "Left", "&&");

            lhs_type
        }
        None => Rc::new(get_mixed()),
    };

    let left_clauses = get_formula(
        binary.lhs.span(),
        binary.lhs.span(),
        binary.lhs,
        context.get_assertion_context_from_block(block_context),
        artifacts,
        &context.settings.algebra_thresholds(),
        context.settings.formula_size_threshold,
    )
    .unwrap_or_default();

    // What the left operand says about `$a[$i]` is about another element once it also writes `$i`.
    let left_clauses: Vec<_> = left_clauses
        .into_iter()
        .filter(|clause| {
            !clause.possibilities.keys().any(|key| {
                left_block_context
                    .assigned_variable_ids
                    .keys()
                    .any(|assigned| uses_variable_as_offset(key.as_bytes(), assigned.as_bytes()))
            })
        })
        .collect();

    for (var_id, var_type) in &left_block_context.locals {
        if left_block_context.assigned_variable_ids.contains_key(var_id) {
            block_context.locals.insert(*var_id, Rc::clone(var_type));
        }
    }

    let cleared_by_left: Vec<Word> = block_context
        .locals
        .keys()
        .filter(|id| id.may_be_access_path() && !left_block_context.locals.contains_key(*id))
        .copied()
        .collect();
    block_context.forget_members(context, cleared_by_left);

    let mut left_referenced_var_ids = left_block_context.conditionally_referenced_variable_ids.clone();
    let mut context_clauses = left_block_context.clauses.iter().map(|v| &**v).collect::<Vec<_>>();
    merge_older_ids(&mut block_context.conditionally_referenced_variable_ids, pre_referenced_var_ids);
    merge_older_assignments(&mut block_context.assigned_variable_ids, pre_assigned_var_ids);
    context_clauses.extend(left_clauses.iter());
    if !left_block_context.reconciled_expression_clauses.is_empty() {
        let left_reconciled_clauses_hashed =
            left_block_context.reconciled_expression_clauses.iter().map(|v| &**v).collect::<HashSet<_>>();

        context_clauses.retain(|c| !left_reconciled_clauses_hashed.contains(c));
        if context_clauses.len() == 1 {
            let first = &context_clauses[0];
            if first.wedge && first.possibilities.is_empty() {
                context_clauses.clear();
            }
        }
    }

    let simplified_clauses = saturate_clauses(context_clauses, &context.settings.algebra_thresholds());
    let (mut left_assertions, active_left_assertions) = find_satisfying_assignments(
        simplified_clauses.as_slice(),
        Some(binary.lhs.span()),
        &mut left_referenced_var_ids,
    );

    if !left_block_context.parent_conflicting_clause_variables.is_empty() {
        left_assertions.retain(|var_id, _| !left_block_context.parent_conflicting_clause_variables.contains(var_id));
    }

    let mut changed_var_ids = WordSet::default();
    let left_true_block_context = left_true_context.and_then(|scope| scope.borrow_mut().take());
    if let Some(left_true_block_context) = &left_true_block_context {
        left_assertions.retain(|variable_id, _| {
            let bytes = variable_id.as_bytes();
            bytes.ends_with(b"()")
                || left_true_block_context.locals.contains_key(variable_id)
                || (memchr::memmem::find(bytes, b"->").is_none()
                    && memchr::memmem::find(bytes, b"::").is_none()
                    && !bytes.contains(&b'['))
        });
    }

    let mut right_block_context = left_true_block_context.unwrap_or_else(|| left_block_context.clone());
    right_block_context.if_body_context.clone_from(&left_block_context.if_body_context);
    right_block_context.known_functions.extend(left_block_context.known_functions.iter().copied());
    right_block_context.known_constants.extend(left_block_context.known_constants.iter().copied());

    if !left_assertions.is_empty() {
        let empty_referenced_vars = WordSet::default();

        reconciler::reconcile_keyed_types(
            context,
            &left_assertions,
            active_left_assertions,
            &mut right_block_context,
            &mut changed_var_ids,
            &empty_referenced_vars,
            &binary.rhs.span(),
            !binary.operator.span().is_zero(),
            !block_context.flags.inside_negation(),
        );
    }

    let partitioned_clauses = BlockContext::partition_unreconciled_clauses(
        &{
            let mut c = left_block_context.clauses.clone();
            c.extend(left_clauses.into_iter().map(Rc::new));
            c
        },
        &changed_var_ids,
    );
    right_block_context.clauses = partitioned_clauses.0;

    for (source, target) in
        get_class_type_relations(binary.lhs, context.get_assertion_context_from_block(&right_block_context))
    {
        right_block_context.add_class_type_relation(source, target);
    }

    right_block_context.assigned_variable_ids.clear();
    let right_true_context = ((true_context.is_some() || block_context.if_body_context.is_some())
        && is_logical_and_operation(binary.rhs))
    .then(|| Rc::new(RefCell::new(None)));
    right_block_context.logical_and_true_context.clone_from(&right_true_context);
    let result_type: TUnion;
    if lhs_type.is_always_falsy() {
        if !block_context.flags.inside_loop_expressions() {
            report_redundant_logical_operation(
                context,
                binary,
                "always falsy",
                "not evaluated",
                "`false`",
                None,
                lhs_type.from_docblock(),
            );
        }

        result_type = get_false().with_from_docblock(lhs_type.from_docblock());
        let mut dead_rhs_context = right_block_context.clone();
        dead_rhs_context.flags.set_has_returned(true);
        binary.rhs.analyze(context, &mut dead_rhs_context, artifacts)?;
    } else {
        binary.rhs.analyze(context, &mut right_block_context, artifacts)?;
        let rhs_type = match artifacts.get_rc_expression_type(&binary.rhs).cloned() {
            Some(rhs_type) => {
                check_logical_operand(context, binary.rhs, &rhs_type, "Right", "&&");

                rhs_type
            }
            None => Rc::new(get_mixed()),
        };

        let left_is_truthy = lhs_type.is_always_truthy();
        if left_is_truthy && !block_context.flags.inside_loop_expressions() {
            // true && x → x (remove left, keep right)
            report_redundant_logical_operation(
                context,
                binary,
                "always truthy",
                "evaluated",
                "the boolean value of the right-hand side",
                Some(false), // remove left
                lhs_type.from_docblock(),
            );
        }

        if rhs_type.is_always_falsy() {
            // x && false → false (no fix)
            if !block_context.flags.inside_loop_expressions() {
                report_redundant_logical_operation(
                    context,
                    binary,
                    "evaluated",
                    "always falsy",
                    "`false`",
                    None,
                    rhs_type.from_docblock(),
                );
            }

            result_type = get_false().with_from_docblock(rhs_type.from_docblock());
        } else if rhs_type.is_always_truthy() {
            // x && true → x (remove right, keep left)
            if !block_context.flags.inside_loop_expressions() {
                report_redundant_logical_operation(
                    context,
                    binary,
                    "evaluated",
                    "always truthy",
                    "the boolean value of the left-hand side",
                    Some(true), // remove right
                    rhs_type.from_docblock(),
                );
            }

            if left_is_truthy {
                result_type = get_true().with_from_docblock(lhs_type.from_docblock() || rhs_type.from_docblock());
            } else {
                result_type = get_bool();
            }
        } else {
            result_type = get_bool();
        }
    }

    right_block_context.logical_and_true_context = None;
    let right_true_context = right_true_context.and_then(|scope| scope.borrow_mut().take());

    artifacts.set_expression_type(binary, result_type);

    inherit_too_wide_thrown_exceptions(context, block_context, &left_block_context);
    if !lhs_type.is_always_falsy() {
        inherit_too_wide_thrown_exceptions(context, block_context, &right_block_context);
    }

    block_context.conditionally_referenced_variable_ids =
        left_block_context.conditionally_referenced_variable_ids.clone();
    block_context
        .conditionally_referenced_variable_ids
        .extend(right_block_context.conditionally_referenced_variable_ids.iter().copied());

    let right_assigned_var_ids = std::mem::take(&mut right_block_context.assigned_variable_ids);
    block_context
        .assigned_variable_ids
        .extend(left_block_context.assigned_variable_ids.iter().map(|(id, offset)| (*id, *offset)));
    block_context.assigned_variable_ids.extend(right_assigned_var_ids.iter().map(|(id, offset)| (*id, *offset)));

    // Propagate clause invalidations from both sides, plus restore pre-existing
    // ones, so parent expressions know which variables had their narrowing voided.
    block_context.parent_conflicting_clause_variables.extend(pre_conflicting_clause_vars);
    block_context
        .parent_conflicting_clause_variables
        .extend(left_block_context.parent_conflicting_clause_variables.iter().copied());
    block_context
        .parent_conflicting_clause_variables
        .extend(right_block_context.parent_conflicting_clause_variables.iter().copied());

    if let Some(if_body_context) = &block_context.if_body_context
        && !block_context.flags.inside_negation()
    {
        let mut if_body_context_inner = if_body_context.borrow_mut();

        let right_true_context = right_true_context.as_ref().unwrap_or(&right_block_context);
        if_body_context_inner.locals.extend(right_true_context.locals.iter().map(|(k, v)| (*k, Rc::clone(v))));
        if_body_context_inner
            .definitely_initialized_properties
            .extend(right_true_context.definitely_initialized_properties.iter().copied());
        if_body_context_inner
            .conditionally_referenced_variable_ids
            .extend(block_context.conditionally_referenced_variable_ids.iter().copied());
        if_body_context_inner
            .assigned_variable_ids
            .extend(block_context.assigned_variable_ids.iter().map(|(k, v)| (*k, *v)));
        if_body_context_inner.reconciled_expression_clauses.extend(partitioned_clauses.1);
    }

    block_context
        .locals
        .extend(left_block_context.locals.iter().map(|(var_id, var_type)| (*var_id, Rc::clone(var_type))));

    for var_id in right_assigned_var_ids.keys() {
        if block_context.locals.contains_key(var_id)
            || var_id.as_bytes().iter().any(|byte| matches!(byte, b'[' | b'-' | b':'))
        {
            continue;
        }

        if let Some(right_type) = right_block_context.locals.get(var_id) {
            let mut possibly_undefined_type = (**right_type).clone();
            possibly_undefined_type.set_possibly_undefined(true, None);
            block_context.locals.insert(*var_id, Rc::new(possibly_undefined_type));
            block_context.possibly_undefined_variable_ids.insert(*var_id);
        }
    }

    forget_members_cleared_by_right_operand(
        context,
        block_context,
        artifacts,
        binary,
        &left_block_context,
        &right_block_context,
    );

    let has_right_assignments =
        right_assigned_var_ids.keys().any(|var_id| right_block_context.locals.contains_key(var_id));

    if has_right_assignments {
        let left_clauses = get_formula(
            binary.lhs.span(),
            binary.lhs.span(),
            binary.lhs,
            context.get_assertion_context_from_block(&left_block_context),
            artifacts,
            &context.settings.algebra_thresholds(),
            context.settings.formula_size_threshold,
        )
        .unwrap_or_default();

        if !left_clauses.is_empty() {
            let negated_left_clauses = negate_or_synthesize(
                &left_clauses,
                binary.lhs,
                context.get_assertion_context_from_block(block_context),
                artifacts,
                &context.settings.algebra_thresholds(),
                context.settings.formula_size_threshold,
            );
            let left_clauses_for_falsy_analysis = saturate_shared_clauses(
                block_context.clauses.iter().cloned().chain(negated_left_clauses.into_iter().map(Rc::new)),
                &context.settings.algebra_thresholds(),
            );
            let mut falsy_referenced_var_ids = WordSet::default();
            let (negated_left_type_assertions, active_negated_left_type_assertions) = find_satisfying_assignments_iter(
                left_clauses_for_falsy_analysis.iter().map(Rc::as_ref),
                Some(binary.lhs.span()),
                &mut falsy_referenced_var_ids,
            );

            if !negated_left_type_assertions.is_empty() {
                let mut changed_var_ids = WordSet::default();
                reconciler::reconcile_keyed_types(
                    context,
                    &negated_left_type_assertions,
                    active_negated_left_type_assertions,
                    &mut left_block_context,
                    &mut changed_var_ids,
                    &falsy_referenced_var_ids,
                    &binary.lhs.span(),
                    false,
                    false,
                );
            }
        }

        merge_short_circuited_assignments(
            context,
            block_context,
            &left_block_context.locals,
            &right_block_context.locals,
            &right_assigned_var_ids,
        );

        for var_id in right_assigned_var_ids.keys() {
            block_context.clauses =
                BlockContext::filter_clauses(context, *var_id, std::mem::take(&mut block_context.clauses), None);
        }

        let assignment_types = ShortCircuitAssignmentTypes {
            when_true: right_assigned_var_ids
                .keys()
                .filter_map(|id| right_block_context.locals.get(id).map(|ty| (*id, Rc::clone(ty))))
                .collect(),
            when_false: get_short_circuit_branch_types(
                binary,
                false,
                context,
                artifacts,
                &left_block_context.locals,
                &right_block_context,
                &right_assigned_var_ids,
            ),
        };

        if block_context.flags.inside_negation()
            && let Some(if_body_context) = &block_context.if_body_context
        {
            let mut if_body_context = if_body_context.borrow_mut();
            if_body_context.locals.extend(assignment_types.when_false.iter().map(|(id, ty)| (*id, Rc::clone(ty))));
        }

        artifacts.short_circuit_assignment_types.insert((binary.start_offset(), binary.end_offset()), assignment_types);
    } else {
        artifacts.short_circuit_assignment_types.remove(&(binary.start_offset(), binary.end_offset()));
    }

    if let Some(true_context) = true_context {
        *true_context.borrow_mut() = Some(
            reconcile_short_circuit_context(
                binary,
                true,
                context,
                artifacts,
                Cow::Owned(right_true_context.unwrap_or(right_block_context)),
            )
            .into_owned(),
        );
    }

    if !block_context.flags.inside_try() && artifacts.get_expression_type(binary.rhs).is_some_and(TUnion::is_never) {
        narrow_after_finishing_left_operand(context, block_context, artifacts, binary.lhs, false);
    }

    Ok(())
}

#[inline]
pub fn analyze_logical_or_operation<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let false_context = block_context.logical_or_false_context.take();
    let left_false_context = is_logical_or_operation(binary.lhs).then(|| Rc::new(RefCell::new(None)));
    let pre_referenced_var_ids = std::mem::take(&mut block_context.conditionally_referenced_variable_ids);
    let pre_assigned_var_ids = std::mem::take(&mut block_context.assigned_variable_ids);
    let if_body_context = block_context.if_body_context.take();
    let was_inside_conditional = block_context.flags.inside_conditional();
    block_context.flags.set_inside_conditional(true);
    block_context.logical_or_false_context.clone_from(&left_false_context);

    binary.lhs.analyze(context, block_context, artifacts)?;

    analyze_logical_or_after_left(
        binary,
        context,
        block_context,
        artifacts,
        false_context,
        left_false_context,
        pre_referenced_var_ids,
        pre_assigned_var_ids,
        if_body_context,
        was_inside_conditional,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn analyze_logical_or_after_left<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    false_context: Option<Rc<RefCell<Option<BlockContext<'ctx>>>>>,
    left_false_context: Option<Rc<RefCell<Option<BlockContext<'ctx>>>>>,
    pre_referenced_var_ids: WordSet,
    pre_assigned_var_ids: WordMap<u32>,
    if_body_context: Option<Rc<RefCell<BlockContext<'ctx>>>>,
    was_inside_conditional: bool,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    block_context.logical_or_false_context = None;
    block_context.flags.set_inside_conditional(was_inside_conditional);
    block_context.if_body_context = if_body_context;

    let mut left_referenced_var_ids = block_context.conditionally_referenced_variable_ids.clone();
    left_referenced_var_ids.retain(|id| !block_context.assigned_variable_ids.contains_key(id));
    merge_older_ids(&mut block_context.conditionally_referenced_variable_ids, pre_referenced_var_ids);
    merge_older_assignments(&mut block_context.assigned_variable_ids, pre_assigned_var_ids);
    let mut left_block_context = block_context.clone();

    let lhs_type = match artifacts.get_rc_expression_type(&binary.lhs).cloned() {
        Some(lhs_type) => {
            check_logical_operand(context, binary.lhs, &lhs_type, "Left", "||");

            lhs_type
        }
        None => Rc::new(get_mixed()),
    };

    let (mut right_block_context, clauses_for_right_analysis) =
        if let Some(left_false_context) = left_false_context.and_then(|scope| scope.borrow_mut().take()) {
            let clauses = left_false_context.clauses.clone();
            (left_false_context, clauses)
        } else {
            let left_clauses = get_formula(
                binary.lhs.span(),
                binary.lhs.span(),
                binary.lhs,
                context.get_assertion_context_from_block(block_context),
                artifacts,
                &context.settings.algebra_thresholds(),
                context.settings.formula_size_threshold,
            )
            .unwrap_or_default();

            let mut negated_left_clauses = negate_or_synthesize(
                &left_clauses,
                binary.lhs,
                context.get_assertion_context_from_block(block_context),
                artifacts,
                &context.settings.algebra_thresholds(),
                context.settings.formula_size_threshold,
            );

            if !left_block_context.reconciled_expression_clauses.is_empty() {
                let left_reconciled_clauses_hashed =
                    left_block_context.reconciled_expression_clauses.iter().map(|v| &**v).collect::<HashSet<_>>();

                negated_left_clauses.retain(|c| !left_reconciled_clauses_hashed.contains(c));

                if negated_left_clauses.len() == 1 {
                    let first = &negated_left_clauses[0];
                    if first.wedge && first.possibilities.is_empty() {
                        negated_left_clauses.clear();
                    }
                }
            }

            let clauses_for_right_analysis = saturate_shared_clauses(
                block_context.clauses.iter().cloned().chain(negated_left_clauses.into_iter().map(Rc::new)),
                &context.settings.algebra_thresholds(),
            );

            (block_context.clone(), clauses_for_right_analysis)
        };

    let (negated_type_assertions, active_negated_type_assertions) = find_satisfying_assignments_iter(
        clauses_for_right_analysis.iter().map(Rc::as_ref),
        Some(binary.lhs.span()),
        &mut left_referenced_var_ids,
    );

    let mut changed_var_ids = WordSet::default();
    let mut right_assigned_var_ids = WordMap::default();

    let result_type: TUnion;
    let right_false_context =
        (false_context.is_some() && is_logical_or_operation(binary.rhs)).then(|| Rc::new(RefCell::new(None)));

    if lhs_type.is_always_truthy() {
        // true || x → true (no fix)
        report_redundant_logical_operation(
            context,
            binary,
            "always true",
            "not evaluated",
            "`true`",
            None,
            lhs_type.from_docblock(),
        );
        result_type = get_true().with_from_docblock(lhs_type.from_docblock());
        let mut dead_rhs_context = right_block_context.clone();
        dead_rhs_context.flags.set_has_returned(true);
        binary.rhs.analyze(context, &mut dead_rhs_context, artifacts)?;
    } else {
        if !negated_type_assertions.is_empty() {
            reconciler::reconcile_keyed_types(
                context,
                &negated_type_assertions,
                active_negated_type_assertions,
                &mut right_block_context,
                &mut changed_var_ids,
                &left_referenced_var_ids,
                &binary.lhs.span(),
                true,
                !block_context.flags.inside_negation(),
            );
        }

        right_block_context.clauses.clone_from(&clauses_for_right_analysis);

        if !changed_var_ids.is_empty() {
            let partiioned_clauses =
                BlockContext::remove_reconciled_clause_refs(&right_block_context.clauses, &changed_var_ids);
            right_block_context.clauses = partiioned_clauses.0;
            right_block_context.reconciled_expression_clauses.extend(partiioned_clauses.1);
        }

        let pre_referenced_var_ids = right_block_context.conditionally_referenced_variable_ids.clone();
        right_block_context.conditionally_referenced_variable_ids.clear();

        let pre_assigned_var_ids = std::mem::take(&mut right_block_context.assigned_variable_ids);

        let tmp_if_body_context = right_block_context.if_body_context;
        right_block_context.if_body_context = None;
        right_block_context.logical_or_false_context.clone_from(&right_false_context);

        binary.rhs.analyze(context, &mut right_block_context, artifacts)?;

        right_block_context.logical_or_false_context = None;
        right_block_context.if_body_context = tmp_if_body_context;

        let rhs_type = match artifacts.get_rc_expression_type(&binary.rhs).cloned() {
            Some(rhs_type) => {
                check_logical_operand(context, binary.rhs, &rhs_type, "Right", "||");

                rhs_type
            }
            None => Rc::new(get_mixed()),
        };

        if lhs_type.is_always_falsy() {
            if rhs_type.is_always_falsy() {
                // false || false → false (no fix)
                let from_docblock = lhs_type.from_docblock() || rhs_type.from_docblock();
                report_redundant_logical_operation(
                    context,
                    binary,
                    "always falsy",
                    "always falsy",
                    "`false`",
                    None,
                    from_docblock,
                );
                result_type = get_false().with_from_docblock(from_docblock);
            } else if rhs_type.is_always_truthy() {
                // false || true → true (no fix)
                let from_docblock = lhs_type.from_docblock() || rhs_type.from_docblock();
                report_redundant_logical_operation(
                    context,
                    binary,
                    "always falsy",
                    "always truthy",
                    "`true`",
                    None,
                    from_docblock,
                );
                result_type = get_true().with_from_docblock(from_docblock);
            } else {
                // false || x → x (remove left, keep right)
                report_redundant_logical_operation(
                    context,
                    binary,
                    "always false",
                    "evaluated",
                    "the boolean value of the right-hand side",
                    Some(false), // remove left
                    lhs_type.from_docblock(),
                );

                result_type = get_bool();
            }
        } else if rhs_type.is_always_falsy() {
            // x || false → x (remove right, keep left)
            report_redundant_logical_operation(
                context,
                binary,
                "evaluated",
                "always falsy",
                "the boolean value of the left-hand side",
                Some(true), // remove right
                rhs_type.from_docblock(),
            );

            result_type = get_bool();
        } else if rhs_type.is_always_truthy() {
            // x || true → true (no fix)
            report_redundant_logical_operation(
                context,
                binary,
                "evaluated",
                "always truthy",
                "`true`",
                None,
                rhs_type.from_docblock(),
            );

            result_type = get_true().with_from_docblock(rhs_type.from_docblock());
        } else {
            result_type = get_bool();
        }

        let mut right_referenced_var_ids = right_block_context.conditionally_referenced_variable_ids.clone();
        merge_older_ids(&mut right_block_context.conditionally_referenced_variable_ids, pre_referenced_var_ids);

        right_assigned_var_ids =
            std::mem::replace(&mut right_block_context.assigned_variable_ids, pre_assigned_var_ids);
        right_block_context
            .assigned_variable_ids
            .extend(right_assigned_var_ids.iter().map(|(id, offset)| (*id, *offset)));

        let right_clauses = get_formula(
            binary.rhs.span(),
            binary.rhs.span(),
            binary.rhs,
            context.get_assertion_context_from_block(block_context),
            artifacts,
            &context.settings.algebra_thresholds(),
            context.settings.formula_size_threshold,
        )
        .unwrap_or_default();

        let mut clauses_for_right_analysis = BlockContext::remove_reconciled_clause_refs(
            &clauses_for_right_analysis,
            &right_assigned_var_ids.keys().copied().collect::<WordSet>(),
        )
        .0;

        clauses_for_right_analysis.extend(right_clauses.into_iter().map(Rc::new));

        let combined_right_clauses =
            saturate_shared_clauses(clauses_for_right_analysis, &context.settings.algebra_thresholds());

        let (mut right_type_assertions, active_right_type_assertions) = find_satisfying_assignments_iter(
            combined_right_clauses.iter().map(Rc::as_ref),
            Some(binary.rhs.span()),
            &mut right_referenced_var_ids,
        );

        right_type_assertions.retain(|var_id, assertions| {
            if right_assigned_var_ids.contains_key(var_id) {
                for conjunction in assertions.iter_mut() {
                    conjunction.retain(|a| !matches!(a, Assertion::Truthy | Assertion::Falsy));
                }
                assertions.retain(|conjunction| !conjunction.is_empty());
            }
            !assertions.is_empty()
        });

        if !right_type_assertions.is_empty() {
            let mut right_changed_var_ids = WordSet::default();

            reconciler::reconcile_keyed_types(
                context,
                &right_type_assertions,
                active_right_type_assertions,
                &mut right_block_context.clone(),
                &mut right_changed_var_ids,
                &right_referenced_var_ids,
                &binary.rhs.span(),
                !binary.operator.span().is_zero(),
                block_context.flags.inside_negation(),
            );
        }

        block_context
            .conditionally_referenced_variable_ids
            .extend(right_block_context.conditionally_referenced_variable_ids.iter().copied());
        block_context.assigned_variable_ids.extend(right_block_context.assigned_variable_ids.clone());
    }

    if let Some(if_body_context) = &block_context.if_body_context {
        let mut if_body_context_inner = if_body_context.borrow_mut();
        for (var_id, right_type) in &right_block_context.locals {
            if let Some(left_type) = left_block_context.locals.get(var_id) {
                if_body_context_inner.locals.insert(
                    *var_id,
                    combine_union_types_rc(
                        right_type,
                        left_type,
                        context.codebase,
                        context.settings.combiner_options(),
                    ),
                );
            } else if right_assigned_var_ids.contains_key(var_id) {
                let mut possibly_undefined_type = (**right_type).clone();
                possibly_undefined_type.set_possibly_undefined(true, None);
                if_body_context_inner.locals.insert(*var_id, Rc::new(possibly_undefined_type));
                if_body_context_inner.possibly_undefined_variable_ids.insert(*var_id);
            }
        }

        if_body_context_inner
            .conditionally_referenced_variable_ids
            .extend(block_context.conditionally_referenced_variable_ids.iter().copied());
        if_body_context_inner
            .assigned_variable_ids
            .extend(block_context.assigned_variable_ids.iter().map(|(k, v)| (*k, *v)));
    }

    forget_members_cleared_by_right_operand(
        context,
        block_context,
        artifacts,
        binary,
        &left_block_context,
        &right_block_context,
    );

    let has_right_assignments =
        right_assigned_var_ids.keys().any(|var_id| right_block_context.locals.contains_key(var_id));

    if has_right_assignments {
        let left_clauses = get_formula(
            binary.lhs.span(),
            binary.lhs.span(),
            binary.lhs,
            context.get_assertion_context_from_block(&left_block_context),
            artifacts,
            &context.settings.algebra_thresholds(),
            context.settings.formula_size_threshold,
        )
        .unwrap_or_default();

        if !left_clauses.is_empty() {
            let left_clauses_for_left_analysis = saturate_shared_clauses(
                block_context.clauses.iter().cloned().chain(left_clauses.iter().cloned().map(Rc::new)),
                &context.settings.algebra_thresholds(),
            );

            let mut left_referenced_var_ids_copy = left_referenced_var_ids.clone();
            let (left_type_assertions, active_left_type_assertions) = find_satisfying_assignments_iter(
                left_clauses_for_left_analysis.iter().map(Rc::as_ref),
                Some(binary.lhs.span()),
                &mut left_referenced_var_ids_copy,
            );

            if !left_type_assertions.is_empty() {
                let mut changed_var_ids = WordSet::default();
                reconciler::reconcile_keyed_types(
                    context,
                    &left_type_assertions,
                    active_left_type_assertions,
                    &mut left_block_context,
                    &mut changed_var_ids,
                    &left_referenced_var_ids,
                    &binary.lhs.span(),
                    false,
                    false,
                );
            }
        }

        merge_short_circuited_assignments(
            context,
            block_context,
            &left_block_context.locals,
            &right_block_context.locals,
            &right_assigned_var_ids,
        );

        for var_id in right_assigned_var_ids.keys() {
            block_context.clauses =
                BlockContext::filter_clauses(context, *var_id, std::mem::take(&mut block_context.clauses), None);
        }

        let assignment_types = ShortCircuitAssignmentTypes {
            when_true: get_short_circuit_branch_types(
                binary,
                true,
                context,
                artifacts,
                &left_block_context.locals,
                &right_block_context,
                &right_assigned_var_ids,
            ),
            when_false: right_assigned_var_ids
                .keys()
                .filter_map(|id| right_block_context.locals.get(id).map(|ty| (*id, Rc::clone(ty))))
                .collect(),
        };

        if let Some(if_body_context) = &block_context.if_body_context {
            let mut if_body_context = if_body_context.borrow_mut();
            if_body_context.locals.extend(assignment_types.when_true.iter().map(|(id, ty)| (*id, Rc::clone(ty))));
        }

        artifacts.short_circuit_assignment_types.insert((binary.start_offset(), binary.end_offset()), assignment_types);
    } else {
        artifacts.short_circuit_assignment_types.remove(&(binary.start_offset(), binary.end_offset()));
    }

    artifacts.set_expression_type(binary, result_type);

    inherit_too_wide_thrown_exceptions(context, block_context, &left_block_context);
    if !lhs_type.is_always_truthy() {
        inherit_too_wide_thrown_exceptions(context, block_context, &right_block_context);
    }

    if let Some(false_context) = false_context {
        let right_false_context =
            if let Some(right_false_context) = right_false_context.and_then(|scope| scope.borrow_mut().take()) {
                right_false_context
            } else {
                let right_clauses = get_formula(
                    binary.rhs.span(),
                    binary.rhs.span(),
                    binary.rhs,
                    context.get_assertion_context_from_block(&right_block_context),
                    artifacts,
                    &context.settings.algebra_thresholds(),
                    context.settings.formula_size_threshold,
                )
                .unwrap_or_default();

                let negated_right_clauses = negate_or_synthesize(
                    &right_clauses,
                    binary.rhs,
                    context.get_assertion_context_from_block(&right_block_context),
                    artifacts,
                    &context.settings.algebra_thresholds(),
                    context.settings.formula_size_threshold,
                );

                right_block_context.clauses = saturate_shared_clauses(
                    right_block_context.clauses.iter().cloned().chain(negated_right_clauses.into_iter().map(Rc::new)),
                    &context.settings.algebra_thresholds(),
                );

                right_block_context
            };

        *false_context.borrow_mut() = Some(right_false_context);
    }

    if !block_context.flags.inside_try() && artifacts.get_expression_type(binary.rhs).is_some_and(TUnion::is_never) {
        narrow_after_finishing_left_operand(context, block_context, artifacts, binary.lhs, true);
    }

    Ok(())
}

/// Analyzes the logical XOR operator (`xor`).
///
/// The `xor` operator evaluates both operands and returns `true` if exactly one of them is truthy,
/// and `false` otherwise. The result type is always `bool`.
/// This function analyzes both operands, checks for problematic types in a boolean context,
/// determines if the result can be statically known, and sets up data flow.
pub fn analyze_logical_xor_operation<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    analyze_operands(binary, context, block_context, artifacts)?;

    let fallback_type = Rc::new(get_mixed());
    let lhs_type = artifacts.get_rc_expression_type(&binary.lhs).unwrap_or(&fallback_type);
    let rhs_type = artifacts.get_rc_expression_type(&binary.rhs).unwrap_or(&fallback_type);

    check_logical_operand(context, binary.lhs, lhs_type, "Left", "xor");
    check_logical_operand(context, binary.rhs, rhs_type, "Right", "xor");

    let known_truthiness = |operand_type: &TUnion| {
        if operand_type.is_always_truthy() {
            Some(true)
        } else if operand_type.is_always_falsy() {
            Some(false)
        } else {
            None
        }
    };

    let result_type = match (known_truthiness(lhs_type), known_truthiness(rhs_type)) {
        (Some(lhs_known), Some(rhs_known)) => {
            let result = lhs_known != rhs_known;
            if !block_context.flags.inside_loop_expressions() {
                let describe = |known: bool| if known { "always true" } else { "always false" };
                report_redundant_logical_operation(
                    context,
                    binary,
                    describe(lhs_known),
                    describe(rhs_known),
                    if result { "`true`" } else { "`false`" },
                    None,
                    lhs_type.from_docblock() || rhs_type.from_docblock(),
                );
            }

            if result { get_true() } else { get_false() }
                .with_from_docblock(lhs_type.from_docblock() || rhs_type.from_docblock())
        }
        _ => get_bool(),
    };

    artifacts.set_rc_expression_type(binary, Rc::new(result_type));

    Ok(())
}

/// Checks a single operand of a logical operation (like AND, OR, XOR) for problematic types.
/// Reports errors for `mixed` and warnings for types that PHP coerces to boolean
/// (e.g., `null`, `array`, `resource`, `object`).
fn check_logical_operand<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    operand: &Expression<'arena>,
    operand_type: &TUnion,
    side: &'static str,
    operator_name: &'static str,
) where
    A: Arena,
{
    if operand_type.is_mixed() {
        context.collector.report_with_code(
            IssueCode::MixedOperand,
            Issue::error(format!("{side} operand in `{operator_name}` operation has `mixed` type."))
                .with_annotation(Annotation::primary(operand.span()).with_message("This has type `mixed`"))
                .with_note(format!(
                    "Using `mixed` in a boolean context like `{operator_name}` is unsafe as its truthiness is unknown."
                ))
                .with_help("Ensure this operand has a known type or explicitly cast to `bool`."),
        );
    } else if operand_type.is_null() {
        context.collector.report_with_code(
            IssueCode::NullOperand,
            Issue::warning(format!(
                "{side} operand in `{operator_name}` operation is `null`, which coerces to `false`."
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("This is `null` (coerces to `false`)"))
            .with_help("Explicitly check for `null` or cast to `bool` if this coercion is not intended."),
        );
    } else if operand_type.is_array() {
        if !context.settings.allow_array_truthy_operand {
            context.collector.report_with_code(
                IssueCode::InvalidOperand,
                Issue::warning(format!("{side} operand in `{operator_name}` operation is an `array`."))
                    .with_annotation(Annotation::primary(operand.span()).with_message("This is an `array`"))
                    .with_note(
                        "Arrays coerce to `false` if empty, `true` if non-empty. This implicit conversion can be unclear.",
                    )
                    .with_help("Consider using `empty()` or `count()` for explicit checks, or cast to `bool`."),
            );
        }
    } else if operand_type.is_objecty() {
        context.collector.report_with_code(
            IssueCode::InvalidOperand,
            Issue::warning(format!("{side} operand in `{operator_name}` operation is an `object`."))
                .with_annotation(Annotation::primary(operand.span()).with_message("This is an `object`"))
                .with_note(
                    "Objects generally coerce to `true` in boolean contexts. Ensure this is the intended behavior.",
                )
                .with_help("If specific truthiness is required, implement a method on the object or cast explicitly."),
        );
    } else if operand_type.is_resource() {
        context.collector.report_with_code(
            IssueCode::InvalidOperand,
            Issue::warning(format!("{side} operand in `{operator_name}` operation is a `resource`."))
                .with_annotation(Annotation::primary(operand.span()).with_message("This is a `resource`"))
                .with_note("Resources generally coerce to `true`. This implicit conversion can be unclear.")
                .with_help("Explicitly check the state of the resource or cast to `bool` if necessary."),
        );
    }
}

/// Helper to report redundant logical operation issues.
///
/// * `side_to_remove`: Controls fix generation:
///   - `None`: No fix offered (just report the issue)
///   - `Some(false)`: Remove left operand, keep right operand
///   - `Some(true)`: Remove right operand, keep left operand
fn report_redundant_logical_operation<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    binary: &Binary<'arena>,
    lhs_description: &str,
    rhs_description: &str,
    result_value_str: &str,
    side_to_remove: Option<bool>,
    from_docblock: bool,
) where
    A: Arena,
{
    let operator_span = binary.operator.span();
    if operator_span.is_zero() {
        // Do not report issues for synthetic nodes.
        return;
    }

    if let Some(remove_right) = side_to_remove
        && expression_has_observable_side_effect(if remove_right { binary.rhs } else { binary.lhs })
    {
        return;
    }

    let issue = Issue::help(format!(
        "Redundant `{}` operation: left operand is {} and right operand is {}.",
        BytesDisplay(binary.operator.as_bytes()),
        lhs_description,
        rhs_description
    ))
    .with_annotation(Annotation::primary(binary.lhs.span()).with_message(format!("Left operand is {lhs_description}")))
    .with_annotation(
        Annotation::secondary(binary.rhs.span()).with_message(format!("Right operand is {rhs_description}")),
    )
    .with_note(format!(
        "The `{}` operator will always return {} in this case.",
        BytesDisplay(binary.operator.as_bytes()),
        result_value_str
    ))
    .with_help(if side_to_remove.is_some() {
        let kept_side = if side_to_remove == Some(true) { "left" } else { "right" };
        format!("Consider simplifying this expression to just the {kept_side} operand.")
    } else {
        format!("Consider simplifying this expression to {result_value_str}.")
    });

    if let Some(remove_right) = side_to_remove {
        let to_remove = if remove_right {
            binary.operator.span().join(binary.rhs.span())
        } else {
            binary.lhs.span().join(binary.operator.span())
        };

        let (code, issue) = docblock_variant(IssueCode::RedundantLogicalOperation, issue, from_docblock);
        context.collector.propose_with_code(code, issue, |edits| {
            edits.push(TextEdit::delete(to_remove).with_safety(Safety::PotentiallyUnsafe));
        });
    } else {
        let (code, issue) = docblock_variant(IssueCode::RedundantLogicalOperation, issue, from_docblock);
        context.collector.report_with_code(code, issue);
    }
}

#[inline]
const fn is_logical_and_operation(expression: &Expression<'_>) -> bool {
    matches!(
        expression.unparenthesized(),
        Expression::Binary(Binary { operator: BinaryOperator::And(_) | BinaryOperator::LowAnd(_), .. })
    )
}

#[inline]
const fn is_logical_or_operation(expression: &Expression<'_>) -> bool {
    matches!(
        expression.unparenthesized(),
        Expression::Binary(Binary { operator: BinaryOperator::Or(_) | BinaryOperator::LowOr(_), .. })
    )
}
