use mago_allocator::Arena;
use std::borrow::Cow;
use std::rc::Rc;

use mago_algebra::AssertionMap;
use mago_algebra::clause::Clause;
use mago_algebra::find_satisfying_assignments;
use mago_codex::assertion::Assertion;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Binary;
use mago_syntax::cst::Call;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Node;
use mago_syntax::cst::Variable;
use mago_text_edit::Safety;
use mago_text_edit::TextEdit;
use mago_word::Word;
use mago_word::WordSet;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::access::property_access::is_isset_from_loop_mixed;
use crate::formula::add_access_base_clauses;
use crate::reconciler::reconcile_keyed_types;
use crate::utils::docblock::docblock_variant;
use crate::utils::expression::has_assignment;
use crate::utils::expression::merge_conditional_locals;
use crate::utils::misc::unwrap_expression;

/// Analyzes the null coalescing operator (`??`).
///
/// The result type is determined as follows:
/// - If the left-hand side (LHS) is definitely `null`, the result type is the type of the right-hand side (RHS).
///   A hint is issued about the LHS always being `null`.
/// - If the LHS is definitely not `null`, the result type is the type of the LHS. The RHS is still analyzed
///   for potential errors but does not contribute to the result type. A hint is issued about the RHS being redundant.
/// - If the LHS is nullable (can be `null` or other types), the result type is the union of the
///   non-null parts of the LHS and the type of the RHS.
/// - If the LHS type is unknown (`mixed`), the result type is `mixed`.
#[allow(clippy::unwrap_used)]
pub fn analyze_null_coalesce_operation<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let was_inside_isset = block_context.flags.inside_isset();
    let was_inside_coalesce = block_context.flags.inside_coalesce();
    block_context.flags.set_inside_isset(match binary.lhs {
        Expression::Variable(_) | Expression::Access(_) | Expression::ArrayAccess(_) => true,
        Expression::Call(Call::NullSafeMethod(call)) => matches!(call.object, Expression::Variable(_)),
        _ => false,
    });
    block_context.flags.set_inside_coalesce(true);
    binary.lhs.analyze(context, block_context, artifacts)?;
    block_context.flags.set_inside_isset(was_inside_isset);
    block_context.flags.set_inside_coalesce(was_inside_coalesce);

    let lhs_is_never_defined = matches!(binary.lhs, Expression::Variable(Variable::Direct(variable))
        if !block_context.locals.contains_key(&word(variable.name))
            && !block_context.variables_possibly_in_scope.contains(&word(variable.name))
            && !block_context.flags.has_extracted_variables()
            && !block_context.flags.may_have_included_variables()
            && !block_context.flags.inside_loop()
            && block_context.scope.get_function_like().is_some());
    if lhs_is_never_defined {
        binary.rhs.analyze(context, block_context, artifacts)?;
        let rhs_type = artifacts.get_rc_expression_type(&binary.rhs).cloned().unwrap_or_else(|| Rc::new(get_mixed()));
        artifacts.set_rc_expression_type(binary, rhs_type);

        return Ok(());
    }

    let lhs_type_option = artifacts.get_rc_expression_type(&binary.lhs);

    let Some(lhs_type) = lhs_type_option else {
        binary.rhs.analyze(context, block_context, artifacts)?;

        artifacts.set_expression_type(binary, get_mixed());

        return Ok(());
    };

    let mut result_type: TUnion;
    let mut rhs_is_never = false;

    let is_static_var = is_rooted_in_static_local(binary.lhs, &block_context.static_locals);

    if lhs_type.is_null() && !is_static_var {
        context.collector.propose_with_code(
            IssueCode::RedundantNullCoalesce,
            Issue::help("Redundant null coalesce: left-hand side is always `null`.")
                .with_annotation(Annotation::primary(binary.lhs.span()).with_message("This is always `null`"))
                .with_annotation(
                    Annotation::secondary(binary.rhs.span())
                        .with_message("This right-hand side will always be evaluated"),
                )
                .with_note("The right-hand side of `??` will always be evaluated.")
                .with_help("Consider directly using the right-hand side expression."),
            |edits| {
                edits.push(
                    TextEdit::delete(binary.lhs.span().join(binary.operator.span()))
                        .with_safety(Safety::PotentiallyUnsafe),
                );
            },
        );

        binary.rhs.analyze(context, block_context, artifacts)?;
        result_type = artifacts.get_expression_type(&binary.rhs).cloned().unwrap_or_else(get_mixed); // Fallback if RHS analysis fails
    } else if !lhs_type.has_nullish()
        && !lhs_type.possibly_undefined()
        && !lhs_type.possibly_undefined_from_try()
        && !is_static_var
    {
        let (code, issue) = docblock_variant(
            IssueCode::RedundantNullCoalesce,
            Issue::help(
                "Redundant null coalesce: left-hand side can never be `null` or undefined."
            )
            .with_annotation(Annotation::primary(binary.lhs.span()).with_message(format!(
                "This expression (type `{}`) is never `null` or undefined",
                lhs_type.get_id()
            )))
            .with_annotation(
                Annotation::secondary(binary.rhs.span()).with_message("This right-hand side will never be evaluated"),
            )
            .with_note(
                "The null coalesce operator `??` only evaluates the right-hand side if the left-hand side is `null` or not set.",
            )
            .with_help("Consider removing the `??` operator and the right-hand side expression."),
            lhs_type.from_docblock(),
        );
        context.collector.propose_with_code(code, issue, |edits| {
            edits.push(
                TextEdit::delete(binary.operator.span().join(binary.rhs.span())).with_safety(Safety::PotentiallyUnsafe),
            );
        });

        result_type = (**lhs_type).clone();

        // Analyze the unreachable right-hand side in a separate disposable context
        // Prevents its terminating control flow and recorded thrown exceptions from affecting the remainder of the block
        let mut dead_rhs_context = block_context.clone();
        dead_rhs_context.flags.set_has_returned(true);
        binary.rhs.analyze(context, &mut dead_rhs_context, artifacts)?;
    } else {
        let mut non_null_lhs_type =
            if is_isset_from_loop_mixed(Some(lhs_type)) { (**lhs_type).clone() } else { lhs_type.to_non_nullable() };
        non_null_lhs_type.set_possibly_undefined(false, Some(false));
        let has_returned = block_context.flags.has_returned();
        let pre_rhs_locals = has_assignment(Node::Expression(binary.rhs)).then(|| block_context.locals.clone());
        block_context.flags.set_has_returned(false);
        binary.rhs.analyze(context, block_context, artifacts)?;
        block_context.flags.set_has_returned(block_context.flags.has_returned() && has_returned);

        if let Some(pre_rhs_locals) = pre_rhs_locals {
            if artifacts.get_expression_type(&binary.rhs).is_some_and(TUnion::is_never) {
                block_context.locals = pre_rhs_locals;
            } else {
                merge_conditional_locals(context, block_context, &pre_rhs_locals);
            }
        }

        let rhs_type =
            artifacts.get_expression_type(&binary.rhs).map_or_else(|| Cow::Owned(get_mixed()), Cow::Borrowed);

        rhs_is_never = rhs_type.is_never();

        result_type =
            combine_union_types(&non_null_lhs_type, &rhs_type, context.codebase, context.settings.combiner_options());
    }

    // If we have assert($x !== null || $y !== null), then $x ?? $y cannot be null
    if result_type.is_nullable() {
        let assertion_context = context.get_assertion_context_from_block(block_context);
        if let (Some(lhs_var), Some(rhs_var)) =
            (assertion_context.get_expression_id(binary.lhs), assertion_context.get_expression_id(binary.rhs))
        {
            let rules_out_null = |clause: &Clause, variable: &Word| {
                clause.possibilities.get(variable).is_some_and(|assertions| {
                    !assertions.is_empty()
                        && assertions.values().all(|assertion| match assertion {
                            Assertion::IsNotIdentical(TAtomic::Null)
                            | Assertion::IsNotType(TAtomic::Null)
                            | Assertion::Truthy
                            | Assertion::NonEmpty
                            | Assertion::IsIsset => true,
                            Assertion::IsType(atomic) => {
                                !atomic.is_null() && !atomic.is_mixed() && !atomic.is_generic_parameter()
                            }
                            _ => false,
                        })
                })
            };

            if block_context.clauses.iter().any(|clause| {
                clause.possibilities.len() == 2 && rules_out_null(clause, &lhs_var) && rules_out_null(clause, &rhs_var)
            }) {
                result_type = result_type.to_non_nullable();
            }
        }
    }

    artifacts.set_rc_expression_type(binary, Rc::new(result_type));

    if rhs_is_never {
        let assertion_context = context.get_assertion_context_from_block(block_context);
        let lhs_span = binary.lhs.span();
        let mut clauses = vec![];
        if let Some(lhs_id) = assertion_context.get_expression_id(binary.lhs) {
            let isset = Assertion::IsIsset;
            clauses.push(Clause::new(
                AssertionMap::from_iter([(lhs_id, AssertionMap::from_iter([(isset.to_hash(), isset)]))]),
                lhs_span,
                lhs_span,
                None,
                None,
                None,
            ));
        }

        add_access_base_clauses(binary.lhs, &mut clauses, lhs_span, lhs_span, assertion_context, artifacts);

        let mut referenced_variable_ids = WordSet::default();
        let (assertions, active_assertions) = find_satisfying_assignments(&clauses, None, &mut referenced_variable_ids);

        reconcile_keyed_types(
            context,
            &assertions,
            active_assertions,
            block_context,
            &mut WordSet::default(),
            &referenced_variable_ids,
            &lhs_span,
            false,
            false,
        );
    }

    Ok(())
}

fn is_rooted_in_static_local(expr: &Expression<'_>, static_locals: &WordSet) -> bool {
    match unwrap_expression(expr) {
        Expression::Variable(Variable::Direct(var)) => static_locals.contains(&word(var.name)),
        Expression::ArrayAccess(access) => is_rooted_in_static_local(access.array, static_locals),
        _ => false,
    }
}
