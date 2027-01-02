use mago_allocator::Arena;
use std::rc::Rc;

use mago_algebra::AssertionMap;

use mago_algebra::clause::Clause;
use mago_algebra::disjoin_clauses;
use mago_codex::assertion::Assertion;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::derived::TDerived;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combine_union_types_rc;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_array_value_parameter;
use mago_codex::ttype::get_empty_keyed_array;
use mago_codex::ttype::get_empty_string;
use mago_codex::ttype::get_literal_int;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_mixed_keyed_array;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_null;
use mago_codex::ttype::store_ints_as_floats;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Access;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::AssignmentOperator;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Call;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Construct;
use mago_syntax::cst::Expression;
use mago_syntax::cst::StaticPropertyAccess;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::WordSet;
use mago_word::concat_word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::CheckpointAction;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::ReferenceConstraint;
use crate::context::block::ReferenceConstraintSource;
use crate::context::scope::var_has_root;
use crate::context::scope::var_references_dynamic;
use crate::error::AnalysisError;
use crate::expression::array_access::is_delayed_fetch;
use crate::expression::binary::is_read_after;
use crate::expression::find_expression_logic_issues;
use crate::formula::get_formula;
use crate::formula::negate_or_synthesize;
use crate::invocation::arguments::holds_closure;
use crate::invocation::arguments::register_closure_hints;
use crate::invocation::post_process::forget_method_call_results;
use crate::invocation::post_process::references_method_call_key;
use crate::reconciler::is_unproven_item;
use crate::resolver::function::is_builtin_function_call;
use crate::utils::docblock::check_docblock_type_incompatibility;
use crate::utils::docblock::get_type_from_var_docblock;
use crate::utils::expected_type::creates_object;
use crate::utils::expected_type::get_written_type;
use crate::utils::expected_type::infer_for_expected_type;
use crate::utils::expression::array::get_array_target_type_given_index;
use crate::utils::expression::array::has_unproven_items;
use crate::utils::expression::expression_has_logic;
use crate::utils::expression::get_access_base_expressions;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_expression_id;
use crate::utils::expression::get_non_nullsafe_expression_id;
use crate::utils::expression::get_root_expression_id;
use crate::utils::expression::uses_variable_as_offset;
use crate::utils::misc::unwrap_expression;
use crate::utils::template::with_template_bounds;

mod array_assignment;
mod property_assignment;
mod static_property_assignment;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PropertyWriteKind {
    Direct,
    Coalesce,
    Mutation,
    ArrayAccessMutation,
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Assignment<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_assignment(
            context,
            block_context,
            artifacts,
            Some(self.span()),
            self.lhs,
            Some(&self.operator),
            Some(self.rhs),
            None,
        )
    }
}

pub fn analyze_assignment<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    assignment_span: Option<Span>,
    target_expression: &'ast Expression<'arena>,
    mut assignment_operator: Option<&AssignmentOperator>,
    source_expression: Option<&'ast Expression<'arena>>,
    source_type: Option<TUnion>,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    if let Some(AssignmentOperator::Assign(_)) = assignment_operator {
        assignment_operator = None;
    }

    if assignment_operator.is_none() {
        analyze_assignment_target(target_expression, context, block_context, artifacts)?;
    }

    if block_context.flags.inside_try()
        && (block_context.catch_scope.is_some() || block_context.finally_scope.is_some())
        && matches!(target_expression, Expression::Variable(_) | Expression::ArrayAccess(_))
        && let Some(root_variable_id) = get_root_expression_id(target_expression)
    {
        block_context.record_type_before_overwrite(context, root_variable_id, false);
    }

    let target_variable_id = get_block_expression_id(target_expression, context, block_context);
    if block_context.flags.inside_try()
        && matches!(target_expression, Expression::Access(_))
        && let Some(target_variable_id) = target_variable_id
    {
        block_context.record_type_before_overwrite(context, target_variable_id, false);
    }

    let mut existing_target_type = None;
    if let Some(target_variable_id) = &target_variable_id {
        block_context.conditionally_referenced_variable_ids.remove(target_variable_id);
        block_context.assigned_variable_ids.insert(*target_variable_id, target_expression.start_offset());
        block_context.possibly_assigned_variable_ids.insert(*target_variable_id);

        existing_target_type = block_context.locals.get(target_variable_id).cloned();
    }

    if let (Some(source_expression), Some(target_variable_id)) = (source_expression, &target_variable_id)
        && assignment_operator.is_none()
        && matches!(target_expression, Expression::Variable(_))
        && is_closure_expression(source_expression)
        && let Some(preliminary_type) = get_closure_expression_type(context.source_file, source_expression)
    {
        block_context.locals.insert(*target_variable_id, Rc::new(preliminary_type));
    }

    if assignment_operator.is_none()
        && let Some(source_expression) = source_expression
    {
        analyze_assignment_target_indices(target_expression, source_expression, context, block_context, artifacts)?;
    }

    let mut hinted_closures = Vec::new();
    if let Some(source_expression) = source_expression
        && matches!(assignment_operator, None | Some(AssignmentOperator::Coalesce(_)))
        && holds_closure(source_expression)
        && let Some(written_type) = get_written_type(context, block_context, artifacts, target_expression)
    {
        register_closure_hints(context, artifacts, source_expression, &written_type, &mut hinted_closures);
    }

    let mut assignment_operation_type = None;
    if let Some(source_expression) = source_expression {
        let was_inside_general_use = block_context.flags.inside_general_use();
        block_context.flags.set_inside_general_use(true);

        match assignment_operator {
            None => {
                source_expression.analyze(context, block_context, artifacts)?;
            }
            // this rewrites $a += 4 and $a ??= 4 to $a = $a + 4 and $a = $a ?? 4 respectively
            Some(assignment_operator) => {
                artifacts.begin_expression_type_checkpoint();
                block_context.flags.set_inside_assignment_operation(true);

                if !matches!(assignment_operator, AssignmentOperator::Coalesce(_)) {
                    let appended_type = if matches!(assignment_operator, AssignmentOperator::Concat(_)) {
                        get_empty_string()
                    } else {
                        get_literal_int(0)
                    };
                    type_appended_item(artifacts, target_expression, appended_type);
                }

                let binary_expression = Expression::Binary(Binary {
                    lhs: context.arena.alloc(target_expression.clone()),
                    operator: match assignment_operator {
                        AssignmentOperator::Addition(span) => BinaryOperator::Addition(*span),
                        AssignmentOperator::Subtraction(span) => BinaryOperator::Subtraction(*span),
                        AssignmentOperator::Multiplication(span) => BinaryOperator::Multiplication(*span),
                        AssignmentOperator::Division(span) => BinaryOperator::Division(*span),
                        AssignmentOperator::Modulo(span) => BinaryOperator::Modulo(*span),
                        AssignmentOperator::Exponentiation(span) => BinaryOperator::Exponentiation(*span),
                        AssignmentOperator::Concat(span) => BinaryOperator::StringConcat(*span),
                        AssignmentOperator::BitwiseAnd(span) => BinaryOperator::BitwiseAnd(*span),
                        AssignmentOperator::BitwiseOr(span) => BinaryOperator::BitwiseOr(*span),
                        AssignmentOperator::BitwiseXor(span) => BinaryOperator::BitwiseXor(*span),
                        AssignmentOperator::LeftShift(span) => BinaryOperator::LeftShift(*span),
                        AssignmentOperator::RightShift(span) => BinaryOperator::RightShift(*span),
                        AssignmentOperator::Coalesce(span) => BinaryOperator::NullCoalesce(*span),
                        #[allow(clippy::unreachable)]
                        AssignmentOperator::Assign(_) => unreachable!(),
                    },
                    rhs: context.arena.alloc(source_expression.clone()),
                });

                block_context.flags.set_reads_left_operand_last(
                    !matches!(assignment_operator, AssignmentOperator::Coalesce(_))
                        && is_delayed_fetch(target_expression),
                );
                if let Err(error) = binary_expression.analyze(context, block_context, artifacts) {
                    artifacts.finish_expression_type_checkpoint(CheckpointAction::Keep);
                    return Err(error);
                }

                if !matches!(assignment_operator, AssignmentOperator::Coalesce(_)) {
                    report_string_offset_write(context, artifacts, target_expression, "use an assign-op operator on");
                }
                block_context.flags.set_inside_assignment_operation(false);
                assignment_operation_type = if let Some(assignment_span) = assignment_span {
                    artifacts.get_rc_expression_type(&assignment_span).cloned()
                } else {
                    None
                };

                artifacts.finish_expression_type_checkpoint(CheckpointAction::Merge);
            }
        }

        if expression_has_logic(source_expression) {
            find_expression_logic_issues(source_expression, context, block_context, artifacts);
        }

        block_context.flags.set_inside_general_use(was_inside_general_use);
        for closure in &hinted_closures {
            artifacts.closure_signature_hints.remove(closure);
        }
    }

    let source_type: Rc<TUnion> = if let Some(source_type) = source_type {
        Rc::new(source_type)
    } else if let Some(assignment_operation_type) = assignment_operation_type {
        assignment_operation_type
    } else if let Some(source_expression) = source_expression {
        if let Some(source_type) = artifacts.get_rc_expression_type(&source_expression) {
            Rc::clone(source_type)
        } else {
            Rc::new(get_mixed())
        }
    } else {
        Rc::new(get_mixed())
    };

    // A `@var` without a name on a destructuring statement types the destructured value, not each target.
    let source_type = if source_expression.is_some()
        && assignment_operator.is_none()
        && matches!(target_expression, Expression::Array(_) | Expression::List(_))
        && let Some((docblock_type, _)) = get_type_from_var_docblock(context, block_context, artifacts, None, true)
    {
        Rc::new(docblock_type)
    } else {
        source_type
    };

    if let (Some(target_variable_id), None) = (&target_variable_id, assignment_operator)
        && block_context.flags.inside_loop()
        && !block_context.flags.inside_assignment_operation()
        && let Some(Expression::Clone(clone_expression)) = source_expression
        && let Expression::Variable(Variable::Direct(cloned_var)) = clone_expression.object
        && cloned_var.name == target_variable_id.as_bytes()
        && let Some(assignment_span) = assignment_span
    {
        context.collector.report_with_code(
            IssueCode::CloneInsideLoop,
            Issue::warning(format!(
                "Cloning variable `{target_variable_id}` onto itself inside a loop might not have the intended effect."
            ))
            .with_annotation(
                Annotation::primary(assignment_span).with_message("Cloning onto self within loop")
            )
            .with_note(
                "This pattern overwrites the variable with a fresh clone on each loop iteration."
            )
            .with_note(
                "If the intent was to modify a copy of the variable defined *outside* the loop, the clone should happen *before* the loop starts."
            )
            .with_help(
                format!(
                    "Consider cloning `{target_variable_id}` before the loop if you need a copy, or revise the loop logic if cloning onto itself is not the desired behavior."
                )
            ),
        );
    }

    let self_assigned_facts = target_variable_id
        .filter(|_| {
            assignment_operator.is_none()
                && matches!(
                    (target_expression, source_expression.map(unwrap_expression)),
                    (Expression::Variable(Variable::Direct(target)), Some(Expression::Variable(Variable::Direct(source))))
                        if target.name == source.name
                )
        })
        .map(|target_id| {
            block_context
                .locals
                .iter()
                .filter(|(id, _)| {
                    **id != target_id
                        && (var_has_root(**id, target_id)
                            || uses_variable_as_offset(id.as_bytes(), target_id.as_bytes()))
                })
                .map(|(id, fact)| (*id, Rc::clone(fact)))
                .collect::<Vec<_>>()
        });

    let existing_target_type =
        existing_target_type.or_else(|| target_variable_id.and_then(|id| block_context.locals.get(&id).cloned()));
    if let (Some(target_variable_id), Some(existing_target_type)) = (&target_variable_id, &existing_target_type) {
        block_context.remove_descendants(context, *target_variable_id, existing_target_type, Some(&source_type));
        if matches!(target_expression, Expression::Access(Access::Property(_))) {
            block_context.locals.insert(*target_variable_id, Rc::clone(existing_target_type));
        }
    } else {
        if let Some(target_variable_id) = target_variable_id {
            block_context.remove_variable_from_conflicting_clauses(context, target_variable_id, None);
        }

        let root_var_id = get_root_expression_id(target_expression);

        if let Some(root_var_id) = root_var_id
            && let Some(existing_root_type) = block_context.locals.get(&root_var_id).cloned()
        {
            block_context.remove_variable_from_conflicting_clauses(context, root_var_id, Some(&existing_root_type));
        }
    }

    let property_write_kind = match assignment_operator {
        Some(AssignmentOperator::Coalesce(_)) => PropertyWriteKind::Coalesce,
        Some(_) => PropertyWriteKind::Mutation,
        None if source_expression.is_some_and(Expression::is_reference) => PropertyWriteKind::Mutation,
        None => PropertyWriteKind::Direct,
    };

    let was_target_analyzed = block_context.flags.target_operands_analyzed();
    block_context.flags.set_target_operands_analyzed(assignment_operator.is_some());
    let successful = assign_to_expression(
        context,
        block_context,
        artifacts,
        target_expression,
        target_variable_id,
        source_expression,
        Rc::clone(&source_type),
        source_expression.is_none(),
        property_write_kind,
    );
    block_context.flags.set_target_operands_analyzed(was_target_analyzed);
    let successful = successful?;
    block_context.locals.extend(self_assigned_facts.into_iter().flatten());

    if !successful {
        if matches!(
            target_expression,
            Expression::Identifier(_) | Expression::ConstantAccess(_) | Expression::Access(Access::ClassConstant(_))
        ) {
            context.collector.report_with_code(
                IssueCode::AssignmentToConstant,
                Issue::error("Cannot assign to a constant.")
                    .with_annotation(
                        Annotation::primary(target_expression.span())
                            .with_message("Attempting assignment to constant here."),
                    )
                    .with_note("Constants cannot be reassigned after definition.")
                    .with_help("Assign the value to a variable instead, or remove the assignment."),
            );
        } else {
            context.collector.report_with_code(
                IssueCode::InvalidAssignment,
                Issue::error("Invalid target for assignment.")
                    .with_annotation(
                        Annotation::primary(target_expression.span())
                            .with_message("This expression cannot be assigned to."),
                    )
                    .with_note(
                        "Assignments require a valid variable, array element, or object property on the left-hand side."
                    )
                    .with_help(
                        "Ensure the left side of the assignment is a valid target (e.g., `$variable`, `$array[key]`, `$object->property`)."
                    ),
            );
        }
    }

    if successful
        && assignment_operator.is_none()
        && let (Some(target_variable_id), Some(source_expression)) = (target_variable_id, source_expression)
        && matches!(target_expression, Expression::Variable(_))
    {
        add_access_assignment_clauses(target_variable_id, source_expression, context, block_context, artifacts);
    }

    if let Some(assignment_span) = assignment_span {
        let stored_type = match target_expression {
            Expression::Access(Access::Property(property_access)) => artifacts.get_rc_expression_type(property_access),
            Expression::Access(Access::StaticProperty(property_access)) => {
                artifacts.get_rc_expression_type(property_access)
            }
            _ => None,
        };

        let source_type = match stored_type {
            Some(stored_type) if successful && source_expression.is_some_and(creates_object) => Rc::clone(stored_type),
            Some(stored_type) if successful && source_type.types.iter().any(TAtomic::is_int) => {
                Rc::new(store_ints_as_floats(stored_type, (*source_type).clone()))
            }
            _ => source_type,
        };

        artifacts.set_rc_expression_type(&assignment_span, source_type);
    }

    Ok(())
}

fn add_access_assignment_clauses<'ctx, 'arena, A>(
    target_variable_id: Word,
    source_expression: &Expression<'arena>,
    context: &Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &AnalysisArtifacts,
) where
    A: Arena,
{
    for base in get_access_base_expressions(source_expression, artifacts) {
        let Some(base_id) = get_block_expression_id(base, context, block_context) else {
            continue;
        };

        let base_id = get_non_nullsafe_expression_id(base_id).unwrap_or(base_id);
        if var_has_root(base_id, target_variable_id) {
            continue;
        }

        let target_null = Assertion::IsType(TAtomic::Null);
        let base_not_null = Assertion::IsNotType(TAtomic::Null);
        let possibilities = AssertionMap::from_iter([
            (target_variable_id, AssertionMap::from_iter([(target_null.to_hash(), target_null)])),
            (base_id, AssertionMap::from_iter([(base_not_null.to_hash(), base_not_null)])),
        ]);

        block_context.clauses.push(Rc::new(Clause::new(
            possibilities,
            source_expression.span(),
            source_expression.span(),
            Some(false),
            Some(true),
            Some(true),
        )));
    }
}

pub(crate) fn assign_to_expression<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    target_expression: &'ast Expression<'arena>,
    target_expression_id: Option<Word>,
    source_expression: Option<&'ast Expression<'arena>>,
    mut source_type: Rc<TUnion>,
    destructuring: bool,
    property_write_kind: PropertyWriteKind,
) -> Result<bool, AnalysisError>
where
    A: Arena,
{
    let dynamic_variable_id =
        target_expression_id.map_or_else(|| get_dynamic_variable_id(target_expression, artifacts), |_| None);
    if let Some(variable_id) = dynamic_variable_id {
        block_context.remove_variable_from_conflicting_clauses(context, variable_id, None);
        block_context.remove_access_paths_of(variable_id);
        block_context.assigned_variable_ids.insert(variable_id, target_expression.start_offset());
        block_context.possibly_assigned_variable_ids.insert(variable_id);
    }

    let target_expression_id = target_expression_id.or(dynamic_variable_id);
    if let Some(target_expression_id) = target_expression_id {
        artifacts.record_loop_assignment_target(target_expression_id);
    } else if let Some(written_id) = match target_expression {
        // An append or a write at an untracked key still writes the array it belongs to.
        Expression::ArrayAppend(append) => get_block_expression_id(append.array, context, block_context)
            .or_else(|| get_root_expression_id(append.array)),
        Expression::ArrayAccess(access) => get_root_expression_id(access.array),
        _ => None,
    } {
        artifacts.record_loop_assignment_target(written_id);
        if matches!(target_expression, Expression::ArrayAppend(_)) {
            forget_unproven_items(context, block_context, written_id);
        }
    }

    if matches!(target_expression, Expression::Access(_) | Expression::ArrayAccess(_))
        && let Some(target_expression_id) = target_expression_id
        && let Some(docblock_type) = get_documented_type(
            context,
            block_context,
            artifacts,
            target_expression_id,
            target_expression.span(),
            source_expression,
            &source_type,
            false,
        )
    {
        source_type = docblock_type;
    }

    if let Some(source_expression) = source_expression {
        if source_expression.is_reference() != source_type.by_reference() {
            Rc::make_mut(&mut source_type).set_by_reference(source_expression.is_reference());
        }

        analyze_reference_assignment(
            context,
            block_context,
            artifacts,
            target_expression,
            source_expression,
            &source_type,
        )?;
    }

    forget_stable_method_results(block_context, target_expression);

    match target_expression {
        Expression::Variable(target_variable) if let Some(variable_id) = target_expression_id => {
            analyze_assignment_to_variable(
                context,
                block_context,
                artifacts,
                target_variable.span(),
                source_expression,
                source_type,
                variable_id,
                destructuring,
            );

            if !source_expression.is_some_and(Expression::is_reference) {
                write_through_references(
                    context,
                    block_context,
                    artifacts,
                    variable_id,
                    target_variable.start_offset(),
                    false,
                );
            }
        }
        Expression::Access(Access::Property(property_access)) => {
            if source_expression.is_none()
                && let Some(target_expression_id) = target_expression_id
            {
                let existing_type =
                    block_context.locals.get(&target_expression_id).cloned().unwrap_or_else(|| Rc::new(get_mixed()));
                block_context.remove_descendants(context, target_expression_id, &existing_type, Some(&source_type));
            }

            property_assignment::analyze(
                context,
                block_context,
                artifacts,
                property_access,
                &source_type,
                source_expression,
                property_write_kind,
            )?
        }
        Expression::Access(Access::StaticProperty(property_access)) => static_property_assignment::analyze(
            context,
            block_context,
            artifacts,
            property_access,
            &source_type,
            source_expression,
            target_expression_id,
            property_write_kind,
        )?,
        Expression::ArrayAccess(array_access) => {
            array_assignment::analyze(
                context,
                block_context,
                artifacts,
                array_access.into(),
                &source_type,
                source_expression.filter(|_| property_write_kind == PropertyWriteKind::Direct),
            )?;
        }
        Expression::ArrayAppend(array_append) => {
            array_assignment::analyze(
                context,
                block_context,
                artifacts,
                array_append.into(),
                &source_type,
                source_expression.filter(|_| property_write_kind == PropertyWriteKind::Direct),
            )?;
        }
        Expression::Array(array) => {
            analyze_destructuring(
                context,
                block_context,
                artifacts,
                array.span(),
                source_expression,
                &source_type,
                array.elements.as_slice(),
            )?;
        }
        Expression::List(list) => {
            analyze_destructuring(
                context,
                block_context,
                artifacts,
                list.span(),
                source_expression,
                &source_type,
                list.elements.as_slice(),
            )?;
        }
        Expression::Variable(Variable::Indirect(_) | Variable::Nested(_)) => {
            block_context.flags.set_has_extracted_variables(true);
        }
        _ => {
            return Ok(false);
        }
    }

    Ok(true)
}

fn get_documented_type<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    target_id: Word,
    target_span: Span,
    source_expression: Option<&Expression<'arena>>,
    assigned_type: &TUnion,
    allow_unnamed: bool,
) -> Option<Rc<TUnion>>
where
    A: Arena,
{
    let (mut docblock_type, docblock_type_span) =
        get_type_from_var_docblock(context, block_context, artifacts, Some(target_id.as_bytes()), allow_unnamed)?;

    if union_comparator::is_contained(context.codebase, assigned_type, &docblock_type)
        || source_expression
            .is_none_or(|source| infer_for_expected_type(context, artifacts, source, &docblock_type).is_none())
    {
        check_docblock_type_incompatibility(
            context,
            Some(target_id.as_bytes()),
            target_span,
            assigned_type,
            &docblock_type,
            docblock_type_span,
            source_expression,
        );
    }

    docblock_type.set_from_docblock(true);

    Some(Rc::new(docblock_type))
}

fn forget_unproven_items<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    container_id: Word,
) where
    A: Arena,
{
    if !block_context.locals.get(&container_id).is_some_and(|container| has_unproven_items(container)) {
        return;
    }

    let unproven_items = block_context
        .locals
        .keys()
        .copied()
        .filter(|id| {
            *id != container_id && var_has_root(*id, container_id) && is_unproven_item(block_context, id.as_bytes())
        })
        .collect::<Vec<_>>();

    block_context.forget_members(context, unproven_items);
}

fn get_dynamic_variable_id(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> Option<Word> {
    let name_type = match expression {
        Expression::Variable(Variable::Indirect(indirect)) => artifacts.get_expression_type(indirect.expression),
        Expression::Variable(Variable::Nested(nested)) => artifacts.get_expression_type(nested.variable),
        _ => None,
    };

    name_type?.get_single_literal_string_value().map(|name| concat_word!(b"$", name))
}

/// Gives the variables that share a reference with `variable_id` the type just written to it.
pub(crate) fn type_appended_item(
    artifacts: &mut AnalysisArtifacts,
    mut target_expression: &Expression<'_>,
    appended_type: TUnion,
) {
    let mut appended_type = Some(appended_type);
    loop {
        target_expression = match target_expression {
            Expression::ArrayAppend(append) => {
                artifacts.set_expression_type(append, appended_type.take().unwrap_or_else(get_empty_keyed_array));
                append.array
            }
            Expression::ArrayAccess(access) => {
                appended_type = None;
                access.array
            }
            _ => return,
        };
    }
}

pub(crate) fn write_through_references<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    variable_id: Word,
    offset: u32,
    writes_offset: bool,
) where
    A: Arena,
{
    for (alias, always) in block_context.get_reference_aliases(variable_id) {
        let (Some(written_type), Some(existing_type)) =
            (block_context.locals.get(&variable_id).cloned(), block_context.locals.get(&alias).cloned())
        else {
            continue;
        };

        let alias_type = if always {
            written_type
        } else if writes_offset && written_type.is_mixed() && existing_type.is_array() {
            Rc::new(get_mixed_keyed_array())
        } else {
            combine_union_types_rc(&existing_type, &written_type, context.codebase, CombinerOptions::default())
        };

        artifacts.record_loop_assignment_target(alias);
        block_context.possibly_assigned_variable_ids.insert(alias);
        if always {
            block_context.assigned_variable_ids.insert(alias, offset);
        }

        block_context.remove_descendants(context, alias, &existing_type, Some(&alias_type));
        block_context.remove_variable_from_conflicting_clauses(context, alias, None);
        block_context.forget_in_array_facts(alias);
        block_context.derived_local_sources.remove(&alias);
        block_context.locals.insert(alias, alias_type);
    }
}

/// Reports a write PHP rejects on a string offset, such as `$s[0]++` or `$s[0] .= 'x'`, which throw an `Error`.
pub(crate) fn report_string_offset_write<A>(
    context: &mut Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    target_expression: &Expression<'_>,
    action: &str,
) where
    A: Arena,
{
    let Expression::ArrayAccess(array_access) = target_expression else {
        return;
    };

    let Some(base_type) = artifacts.get_expression_type(array_access.array) else {
        return;
    };

    let strings = base_type
        .types
        .iter()
        .filter(|atomic| matches!(atomic, TAtomic::Scalar(scalar) if scalar.is_any_string()))
        .count();
    if strings == 0 {
        return;
    }

    let (code, message) = if strings == base_type.types.len() {
        (IssueCode::InvalidArrayAccess, format!("Cannot {action} a string offset."))
    } else {
        (IssueCode::PossiblyInvalidArrayAccess, format!("Possibly cannot {action} a string offset."))
    };

    context.collector.report_with_code(
        code,
        Issue::error(message)
            .with_annotation(
                Annotation::primary(target_expression.span())
                    .with_message(format!("This offset is on a value of type `{}`", base_type.get_id())),
            )
            .with_note("PHP throws an `Error` here; a string offset can only be read or assigned with `=`.")
            .with_help("Assign the changed character with `=`, or work on a copy of the value."),
    );
}

/// Forgets the remembered results of mutation-free method calls that a write to `target_expression` may change.
pub(crate) fn forget_stable_method_results(block_context: &mut BlockContext<'_>, target_expression: &Expression<'_>) {
    if let Some(root) = get_root_expression_id(target_expression) {
        let belongs_to_root =
            |key: &Word| key.as_bytes().strip_prefix(root.as_bytes()).is_some_and(|suffix| suffix.starts_with(b"->"));

        if !matches!(target_expression, Expression::Variable(_))
            && !block_context.locals.get(&root).is_some_and(|root_type| root_type.is_array())
        {
            block_context.forget_locals(|key, _| references_method_call_key(key) && belongs_to_root(&key));
        }

        block_context.clauses.retain(|clause| !clause.possibilities.keys().any(belongs_to_root));
        block_context.reconciled_expression_clauses.retain(|clause| !clause.possibilities.keys().any(belongs_to_root));
    } else if !matches!(target_expression, Expression::Variable(_)) {
        forget_method_call_results(block_context);
    }
}

fn analyze_reference_assignment<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    target_expression: &'ast Expression<'arena>,
    source_expression: &'ast Expression<'arena>,
    source_type: &Rc<TUnion>,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let Expression::UnaryPrefix(UnaryPrefix {
        operator: UnaryPrefixOperator::Reference(_),
        operand: referenced_expression,
    }) = source_expression
    else {
        return Ok(());
    };

    let target_variable_id = get_block_expression_id(target_expression, context, block_context)
        .or_else(|| get_dynamic_variable_id(target_expression, artifacts));
    let referenced_variable_id = get_block_expression_id(referenced_expression, context, block_context)
        .or_else(|| get_dynamic_variable_id(referenced_expression, artifacts));
    let (Some(target_variable_id), Some(referenced_variable_id)) = (target_variable_id, referenced_variable_id) else {
        return Ok(());
    };

    let is_writable_access = match referenced_expression {
        Expression::ArrayAccess(array_access) => {
            artifacts.get_expression_type(array_access.array).is_some_and(|ty| !ty.has_object_type())
        }
        Expression::Access(Access::Property(property_access)) => artifacts
            .get_expression_type(property_access.object)
            .is_some_and(|object_type| object_type.types.iter().all(TAtomic::is_object_type)),
        Expression::Access(Access::StaticProperty(_)) => true,
        _ => false,
    };

    if is_writable_access && get_root_expression_id(referenced_expression) != Some(target_variable_id) {
        let created_null = source_type.is_nullable()
            && match referenced_expression {
                Expression::ArrayAccess(array_access) => {
                    artifacts.get_expression_type(array_access.array).is_some_and(|container| {
                        container.types.iter().all(|atomic| match atomic {
                            TAtomic::Array(array) => !get_array_value_parameter(array, context.codebase).has_null(),
                            _ => false,
                        })
                    })
                }
                _ => false,
            };

        assign_to_expression(
            context,
            block_context,
            artifacts,
            referenced_expression,
            Some(referenced_variable_id),
            None,
            if created_null { Rc::new(source_type.to_non_nullable()) } else { Rc::clone(source_type) },
            false,
            PropertyWriteKind::Mutation,
        )?;
    }

    block_context.locals.entry(referenced_variable_id).or_insert_with(|| Rc::clone(source_type));

    block_context.by_reference_constraints.remove(&target_variable_id);
    if let Some(property_type) = get_referenced_property_native_type(context, artifacts, referenced_expression) {
        block_context.by_reference_constraints.insert(
            target_variable_id,
            ReferenceConstraint::new(
                referenced_expression.span(),
                ReferenceConstraintSource::Property,
                Some(Rc::new(property_type)),
            ),
        );
    }

    block_context.detach_reference(target_variable_id);

    block_context.references_possibly_from_confusing_scope.remove(&target_variable_id);
    block_context.references_to_external_scope.remove(&target_variable_id);
    block_context.add_conditionally_referenced_variable(target_variable_id.as_bytes());
    block_context.references_in_scope.insert(target_variable_id, referenced_variable_id);
    block_context.referenced_counts.entry(referenced_variable_id).and_modify(|count| *count += 1).or_insert(1);

    let referenced_bytes = referenced_variable_id.as_bytes();
    if memchr::memchr(b'[', referenced_bytes).is_some() || memchr::memmem::find(referenced_bytes, b"->").is_some() {
        block_context.references_to_external_scope.insert(target_variable_id);
    }

    Ok(())
}

/// The native type PHP enforces on a property a reference is bound to, when every class the
/// object may be declares the same one.
fn get_referenced_property_native_type<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    referenced_expression: &Expression<'_>,
) -> Option<TUnion>
where
    A: Arena,
{
    let (class_names, property_name): (Vec<Word>, &[u8]) = match referenced_expression {
        Expression::Access(Access::Property(property_access)) => {
            let ClassLikeMemberSelector::Identifier(property) = &property_access.property else {
                return None;
            };

            let object_type = artifacts.get_expression_type(property_access.object)?;
            let class_names = object_type
                .types
                .iter()
                .map(|atomic| match atomic {
                    TAtomic::Object(TObject::Named(named)) => Some(named.name),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;

            (class_names, property.value)
        }
        Expression::Access(Access::StaticProperty(StaticPropertyAccess {
            class: Expression::Identifier(class),
            property: Variable::Direct(property),
            ..
        })) => (vec![Word::from(context.resolved_names.get(class))], &property.name[1..]),
        _ => return None,
    };

    let mut property_type: Option<TUnion> = None;
    for class_name in class_names {
        let property =
            context.codebase.get_declaring_property(class_name.as_bytes(), &[b"$", property_name].concat())?;
        let declared = &property.type_declaration_metadata.as_ref()?.type_union;
        match &property_type {
            Some(existing) if existing != declared => return None,
            Some(_) => {}
            None => property_type = Some(declared.clone()),
        }
    }

    property_type.filter(|property_type| !property_type.is_mixed())
}

pub fn analyze_assignment_to_variable<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    variable_span: Span,
    source_expression: Option<&Expression<'arena>>,
    mut assigned_type: Rc<TUnion>,
    variable_id: Word,
    destructuring: bool,
) where
    A: Arena,
{
    if let Some(existing_type) = block_context.locals.get(&variable_id).cloned() {
        block_context.remove_descendants(context, variable_id, &existing_type, Some(&assigned_type));
    }

    if let Some(constraint) = block_context.by_reference_constraints.get(&variable_id) {
        if let Some(constraint_type) = constraint.constraint_type.as_ref()
            && !union_comparator::is_contained_by(
                context.codebase,
                &assigned_type,
                constraint_type,
                assigned_type.ignore_nullable_issues(),
                assigned_type.ignore_falsable_issues(),
                false,
                &mut ComparisonResult::default(),
            )
        {
            let assigned_type_str = assigned_type.get_id();
            let constraint_type_str = constraint_type.get_id();
            let primary_error_span = source_expression.map_or(variable_span, mago_span::HasSpan::span);

            let issue = match constraint.source {
                ReferenceConstraintSource::Parameter => {
                    Issue::error(format!(
                        "Invalid assignment to by-reference parameter `{variable_id}`.",
                    ))
                    .with_annotation(Annotation::primary(primary_error_span).with_message(format!(
                        "This value has type `{assigned_type_str}`, but the parameter expects `{constraint_type_str}`.",
                    )))
                    .with_annotation(Annotation::secondary(constraint.constraint_span).with_message(
                        "Parameter is defined with a by-reference type constraint here.",
                    ))
                    .with_note(
                        "Assigning an incompatible type to a by-reference parameter can cause unexpected `TypeError`s in the calling scope.",
                    )
                    .with_help(
                        "If the parameter should have a different type on exit, declare it using a `@param-out` docblock tag.",
                    )
                },
                ReferenceConstraintSource::Argument => {
                    Issue::error(format!(
                        "Potentially invalid assignment to referenced variable `{variable_id}`.",
                    ))
                    .with_annotation(Annotation::primary(primary_error_span).with_message(format!(
                        "This assignment to type `{assigned_type_str}` may violate a reference constraint.",
                    )))
                    .with_annotation(Annotation::secondary(constraint.constraint_span).with_message(
                        format!("Variable was passed as a by-reference argument here, constraining it to type `{constraint_type_str}`."),
                    ))
                    .with_note(
                        "An object may still hold a reference to this variable. Changing its type can lead to a `TypeError` at runtime.",
                    )
                    .with_help(
                        "Ensure this variable's type remains compatible, or refactor to avoid holding onto the external reference.",
                    )
                },
                ReferenceConstraintSource::Static => {
                    Issue::error(format!(
                        "Invalid assignment to constrained static variable `{variable_id}`.",
                    ))
                    .with_annotation(Annotation::primary(primary_error_span).with_message(format!(
                        "This value of type `{assigned_type_str}` is not compatible with the expected type `{constraint_type_str}`.",
                    )))
                    .with_annotation(Annotation::secondary(constraint.constraint_span).with_message(
                        "Static variable's type is constrained here.",
                    ))
                    .with_note(
                        "Static variables maintain their state across function calls. Violating the type constraint can cause errors in subsequent calls.",
                    )
                    .with_help(format!(
                        "Ensure the assigned value is compatible with the `{constraint_type_str}` type.",
                    ))
                },
                ReferenceConstraintSource::Property => {
                    Issue::error(format!(
                        "Invalid assignment to `{variable_id}`, a reference to a typed property.",
                    ))
                    .with_annotation(Annotation::primary(primary_error_span).with_message(format!(
                        "This value of type `{assigned_type_str}` is not compatible with the property type `{constraint_type_str}`.",
                    )))
                    .with_annotation(Annotation::secondary(constraint.constraint_span).with_message(
                        "The reference is bound to this property here.",
                    ))
                    .with_note("PHP checks every write through the reference against the property type and throws a `TypeError`.")
                    .with_help(format!(
                        "Ensure the assigned value is compatible with the `{constraint_type_str}` type.",
                    ))
                },
                ReferenceConstraintSource::Global => {
                    Issue::error(format!(
                        "Invalid assignment to constrained global variable `{variable_id}`.",
                    ))
                    .with_annotation(Annotation::primary(primary_error_span).with_message(format!(
                        "This value of type `{assigned_type_str}` is not compatible with the global's expected type `{constraint_type_str}`.",
                    )))
                    .with_annotation(Annotation::secondary(constraint.constraint_span).with_message(
                        "Global variable is imported with a type constraint here.",
                    ))
                    .with_note(
                        "Global variables are shared across the application. Changing a global to an incompatible type can lead to widespread errors.",
                    )
                    .with_help(format!(
                        "Ensure the assigned value is compatible with the `{constraint_type_str}` type.",
                    ))
                },
            };

            context.collector.report_with_code(IssueCode::ReferenceConstraintViolation, issue);
        }

        if !assigned_type.by_reference() {
            Rc::make_mut(&mut assigned_type).set_by_reference(true);
        }
    }

    if assigned_type.has_nullsafe_null() {
        Rc::make_mut(&mut assigned_type).set_nullsafe_null(false);
    }

    if block_context.references_possibly_from_confusing_scope.contains(&variable_id) {
        context.collector.report_with_code(
            IssueCode::ReferenceReusedFromConfusingScope,
            Issue::warning("Potential unintended modification: This variable may still hold a reference to another variable from a preceding scope.")
                .with_annotation(
                    Annotation::primary(variable_span)
                        .with_message("Assigning a new value here may unintentionally modify the variable this reference points to.")
                )
                .with_note("In PHP, a reference assigned within a block (e.g., an `if` statement or a `foreach` loop) remains active after the block has finished executing.")
                .with_note("Reusing the variable without `unset()` can lead to unexpected side effects.")
                .with_help("To safely reuse this variable, first break the reference by calling `unset()`. For example: `unset($value);`"),
        );
    }

    if variable_id.as_bytes() == b"$this" {
        context.collector.report_with_code(
            IssueCode::AssignmentToThis,
            Issue::error("Cannot assign to `$this`.")
                .with_annotation(
                    Annotation::primary(variable_span).with_message("`$this` cannot be used as an assignment target."),
                )
                .with_note("The `$this` variable is read-only and refers to the current object instance.")
                .with_help("Use a different variable name for the assignment."),
        );
    }

    if assigned_type.is_never() {
        let mut issue =
            Issue::error("Invalid assignment: the right-hand side has type `never` and cannot produce a value.")
                .with_annotation(
                    Annotation::primary(variable_span).with_message("Cannot assign a `never` type value here"),
                );

        if let Some(source_expression) = source_expression
            && let Expression::Binary(_) = source_expression
        {
            issue = issue.with_annotation(
                Annotation::secondary(source_expression.span()).with_message("This expression has type `never`."),
            );
        }

        context.collector.report_with_code(
            IssueCode::ImpossibleAssignment,
            issue
                .with_note(
                    "An expression with type `never` is guaranteed to exit, throw, or loop indefinitely."
                )
                .with_help(
                    "This assignment is unreachable because the right-hand side never completes. Remove the assignment or refactor the preceding code."
                )
        );
    }

    let mut from_docblock = false;
    if let Some(docblock_type) = get_documented_type(
        context,
        block_context,
        artifacts,
        variable_id,
        variable_span,
        source_expression,
        &assigned_type,
        !destructuring,
    ) {
        assigned_type = docblock_type;
        from_docblock = true;
    }

    if !from_docblock
        && assigned_type.is_mixed()
        && !variable_id.as_bytes().starts_with(b"$_")
        && !context.collector.report_ignored(IssueCode::MixedAssignment.as_str(), variable_span)
    {
        let assigned_type_str = assigned_type.get_id();

        let mut issue = Issue::warning(format!(
            "Assigning `{assigned_type_str}` type to a variable may lead to unexpected behavior."
        ));

        if let Some(source_expression) = source_expression
            && let Expression::Binary(_) = source_expression
        {
            issue = issue.with_annotation(
                Annotation::secondary(source_expression.span())
                    .with_message(format!("This expression has type `{assigned_type_str}`.")),
            );
        }

        context.collector.report_with_code(
            IssueCode::MixedAssignment,
            issue.with_annotation(Annotation::primary(variable_span).with_message(format!("Assigning `{assigned_type_str}` type here.")))
                .with_note(format!("Using `{assigned_type_str}` can lead to runtime errors if the variable is used in a way that assumes a specific type."))
                .with_help("Consider using a more specific type to avoid potential issues."),
        );
    }

    if !from_docblock
        && let Some(source_expression) = source_expression
        && if assigned_type.is_bool() {
            is_boolean_logic(source_expression, artifacts)
        } else {
            is_asserting_call(source_expression, artifacts)
        }
    {
        handle_assignment_with_boolean_logic(
            context,
            block_context,
            artifacts,
            variable_span,
            source_expression,
            variable_id,
        );
    }

    block_context.forget_locals(|var_id, _| var_references_dynamic(var_id, variable_id));
    block_context.derived_local_sources.remove(&variable_id);
    block_context.possibly_undefined_variable_ids.remove(&variable_id);
    block_context.class_string_sources.retain(|holder, source| {
        *holder != variable_id && !var_has_root(*source, variable_id) && !var_references_dynamic(*source, variable_id)
    });

    if artifacts.editor.is_some() {
        artifacts.set_rc_expression_type(&variable_span, Rc::clone(&assigned_type));
    }

    if assigned_type.possibly_undefined() || assigned_type.possibly_undefined_from_try() {
        Rc::make_mut(&mut assigned_type).set_possibly_undefined(false, Some(false));
    }

    let holds_object = assigned_type.has_object_type();
    block_context.locals.insert(variable_id, assigned_type);
    block_context.variables_possibly_in_scope.insert(variable_id);

    if holds_object
        && !destructuring
        && let Some(source) = source_expression.map(unwrap_expression)
        && matches!(source, Expression::Variable(_) | Expression::Access(_) | Expression::ArrayAccess(_))
        && let Some(source_id) = get_expression_id(
            source,
            block_context.scope.get_class_like_name(),
            context.resolved_names,
            Some(context.codebase),
        )
        && let source_id = get_non_nullsafe_expression_id(source_id).unwrap_or(source_id)
        && source_id != variable_id
    {
        block_context.object_alias_sources.insert(variable_id, source_id);
    }

    if let Some(source) = source_expression
        && let Expression::Call(Call::Function(function_call)) = unwrap_expression(source)
        && function_call.argument_list.arguments.len() == 1
        && let Some(argument) = function_call.argument_list.arguments.first()
    {
        let is_get_class =
            is_builtin_function_call(function_call, b"get_class", context.resolved_names, context.codebase);
        let is_key_lookup = !is_get_class
            && (is_builtin_function_call(function_call, b"array_key_first", context.resolved_names, context.codebase)
                || is_builtin_function_call(
                    function_call,
                    b"array_key_last",
                    context.resolved_names,
                    context.codebase,
                ));

        if (is_get_class || is_key_lookup)
            && let Some(source_id) = get_expression_id(
                argument.value(),
                block_context.scope.get_class_like_name(),
                context.resolved_names,
                Some(context.codebase),
            )
            && variable_id != source_id
        {
            if is_get_class {
                block_context.class_string_sources.insert(variable_id, source_id);
            } else if let Some(array_type) = block_context.locals.get(&source_id)
                && let Some(value_type) = get_array_union_value_type(array_type, context.codebase)
            {
                block_context.locals.insert(
                    concat_word!(source_id.as_bytes(), b"[", variable_id.as_bytes(), b"]"),
                    Rc::new(value_type),
                );
            }
        }
    }
}

fn get_array_union_value_type(array_type: &TUnion, codebase: &CodebaseMetadata) -> Option<TUnion> {
    let mut value_type: Option<TUnion> = None;
    for atomic in array_type.types.iter() {
        let TAtomic::Array(array) = atomic else {
            return None;
        };

        let array_value_type = get_array_value_parameter(array, codebase);
        value_type = Some(match value_type {
            Some(value_type) => {
                combine_union_types(&value_type, &array_value_type, codebase, CombinerOptions::default())
            }
            None => array_value_type,
        });
    }

    value_type.filter(|value_type| !value_type.is_never())
}

fn destructuring_target<'ast, 'arena>(target: &'ast Expression<'arena>) -> &'ast Expression<'arena> {
    match target {
        Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Reference(_), operand }) => operand,
        target => target,
    }
}

fn analyze_destructuring<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    target_span: Span, // the span of the destructuring target ( list or array )
    source_expression: Option<&'ast Expression<'arena>>, // the expression being destructured
    array_type: &TUnion, // the type of the array being destructured
    target_elements: &'ast [ArrayElement<'arena>], // the elements being destructured
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let mut non_array = false;
    let mut add_null = false;
    let mut null_source = false;

    let array_type = &*with_template_bounds(array_type);
    let source_has_null = array_type.has_null();
    let is_destructurable =
        |atomic: &TAtomic| atomic.is_array() || atomic.extends_or_implements(context.codebase, b"ArrayAccess");
    let is_destructurable_member = |atomic: &TAtomic| {
        is_destructurable(atomic)
            || matches!(atomic, TAtomic::Derived(TDerived::Intersection(intersection)) if intersection.get_base_type().types.iter().all(is_destructurable))
    };
    let partly_scalar = !array_type.is_null()
        && array_type.types.iter().any(is_destructurable_member)
        && array_type.types.iter().all(|atomic| {
            is_destructurable_member(atomic)
                || atomic.is_null()
                || matches!(atomic, TAtomic::Scalar(scalar) if scalar.is_bool() || scalar.is_int() || scalar.is_float())
        })
        && !array_type.types.iter().all(|atomic| is_destructurable_member(atomic) || atomic.is_null());
    let narrowed_type = if partly_scalar {
        Some(TUnion::from_vec(
            array_type.types.iter().filter(|atomic| is_destructurable_member(atomic)).cloned().collect(),
        ))
    } else if source_has_null {
        Some(array_type.to_non_nullable())
    } else {
        None
    };
    let destructure_type: &TUnion = narrowed_type.as_ref().unwrap_or(array_type);
    let can_be_destructured = destructure_type.types.iter().all(is_destructurable_member);

    if array_type.is_null() {
        let mut issue = Issue::error("Destructuring a `null` value.".to_string());

        if let Some(source_expression) = source_expression {
            issue = issue.with_annotation(
                Annotation::primary(source_expression.span()).with_message("This expression is always `null`"),
            );
        } else {
            issue = issue.with_annotation(
                Annotation::primary(target_span).with_message("The value being destructured is always `null`"),
            );
        }

        issue = issue
            .with_note("PHP assigns `null` to every target and emits a warning when destructuring `null`.")
            .with_help("Ensure the value is an array before destructuring it.");

        context.collector.report_with_code(IssueCode::NullDestructuringSource, issue);

        non_array = true;
        null_source = true;
    } else if !can_be_destructured {
        let assigned_type_str = array_type.get_id();

        let mut issue = Issue::error(format!(
            "Invalid destructuring assignment: Cannot unpack type `{assigned_type_str}` into variables.",
        ));

        if let Some(source_expression) = source_expression {
            issue = issue
                .with_annotation(
                    Annotation::primary(source_expression.span())
                        .with_message(format!("This expression has type `{assigned_type_str}`...")),
                )
                .with_annotation(
                    Annotation::secondary(target_span)
                        .with_message("...but this destructuring pattern requires an array."),
                );
        } else {
            issue = issue.with_annotation(Annotation::primary(target_span).with_message(format!(
                "Attempting to destructure a value of type `{assigned_type_str}`, which is not an array."
            )));
        }

        issue = issue
            .with_note("Array destructuring (`[...] = $value;`) requires `$value` to be an array or an object that implements `ArrayAccess`.")
            .with_note(format!(
                "Attempting to destructure a non-array type like `{assigned_type_str}` is an undefined behavior in PHP.",
            ))
            .with_help(
                "Ensure the value on the right-hand side is an array before attempting to destructure it.",
            );

        context.collector.report_with_code(IssueCode::InvalidDestructuringSource, issue);

        non_array = true;
    } else if partly_scalar {
        let assigned_type_str = array_type.get_id();
        let annotation_span = source_expression.map_or(target_span, HasSpan::span);

        context.collector.report_with_code(
            IssueCode::PossiblyInvalidArrayAccess,
            Issue::warning(format!("Destructuring a value of type `{assigned_type_str}` that may not be an array."))
                .with_annotation(
                    Annotation::primary(annotation_span)
                        .with_message(format!("This value has type `{assigned_type_str}`")),
                )
                .with_note("For a value that is not an array, PHP warns and assigns `null` to every target.")
                .with_help("Ensure the value is an array before destructuring it."),
        );

        add_null = true;
    } else if source_has_null && !array_type.ignore_nullable_issues() {
        let assigned_type_str = array_type.get_id();

        let mut issue = Issue::warning(format!("Destructuring a possibly null value of type `{assigned_type_str}`."));

        if let Some(source_expression) = source_expression {
            issue = issue.with_annotation(
                Annotation::primary(source_expression.span())
                    .with_message(format!("This expression has type `{assigned_type_str}` and may be null here")),
            );
        } else {
            issue = issue.with_annotation(Annotation::primary(target_span).with_message(format!(
                "The value being destructured has type `{assigned_type_str}` and may be null here"
            )));
        }

        issue = issue
            .with_note("If the value is null at runtime, every target receives `null` and PHP emits a warning.")
            .with_help("Ensure the value is not null before destructuring, for example with a prior null check.");

        context.collector.report_with_code(IssueCode::PossiblyNullDestructuringSource, issue);

        add_null = true;
    }

    let mut last_index: usize = 0;
    let mut impossible = non_array;

    let has_keyed_elements = target_elements.iter().any(|e| matches!(e, ArrayElement::KeyValue(_)));
    let has_non_keyed_elements = target_elements.iter().any(|e| matches!(e, ArrayElement::Value(_)));
    let has_skipped_elements = target_elements.iter().any(|e| matches!(e, ArrayElement::Missing(_)));

    if has_keyed_elements {
        if has_non_keyed_elements {
            let first_keyed_span =
                // SAFETY: we know that there is at least one keyed element, so this is safe.
                unsafe { target_elements.iter().find(|e| matches!(e, ArrayElement::KeyValue(_))).unwrap_unchecked().span() };

            let first_non_keyed_span =
                // SAFETY: we know that there is at least one non-keyed element, so this is safe.
                unsafe { target_elements.iter().find(|e| matches!(e, ArrayElement::Value(_))).unwrap_unchecked().span() };

            let mut issue = Issue::error("Cannot mix keyed and non-keyed elements in array destructuring.")
                .with_annotation(Annotation::primary(target_span).with_message("This destructuring mixes both styles"))
                .with_note("PHP requires destructuring assignments to use either all list-style elements or all keyed elements, but not both.")
                .with_help("Separate the destructuring into two operations or choose one style.")
            ;

            if first_keyed_span.start.offset < first_non_keyed_span.start.offset {
                issue = issue
                    .with_annotation(Annotation::secondary(first_keyed_span).with_message("This is a keyed element..."))
                    .with_annotation(
                        Annotation::secondary(first_non_keyed_span)
                            .with_message("...and this is a non-keyed (list-style) element"),
                    );
            } else {
                issue = issue
                    .with_annotation(
                        Annotation::secondary(first_non_keyed_span)
                            .with_message("This is a non-keyed (list-style) element..."),
                    )
                    .with_annotation(
                        Annotation::secondary(first_keyed_span).with_message("...and this is a keyed element"),
                    );
            }

            context.collector.report_with_code(IssueCode::MixedDestructuringShape, issue);

            impossible = true;
        }

        if has_skipped_elements {
            let first_skipped_span =
                // SAFETY: we know that there is at least one skipped element, so this is safe.
                unsafe { target_elements.iter().find(|e| matches!(e, ArrayElement::Missing(_))).unwrap_unchecked().span() };
            let first_keyed_span =
                // SAFETY: we know that there is at least one keyed element, so this is safe.
                unsafe { target_elements.iter().find(|e| matches!(e, ArrayElement::KeyValue(_))).unwrap_unchecked().span() };

            let mut issue = Issue::error("Cannot use skipped elements (`,,`) in a keyed array destructuring.")
                .with_annotation(Annotation::primary(target_span).with_message("This destructuring is invalid"))
                .with_help(
                    "To get specific keys, access them directly. Do not mix keyed access with list-style skipping.",
                );

            if first_keyed_span.start.offset < first_skipped_span.start.offset {
                issue = issue
                    .with_annotation(Annotation::secondary(first_keyed_span).with_message("This is a keyed element..."))
                    .with_annotation(
                        Annotation::secondary(first_skipped_span)
                            .with_message("...but skipping elements is only allowed in list-style destructuring"),
                    );
            } else {
                issue = issue
                    .with_annotation(Annotation::primary(target_span).with_message("This destructuring is invalid"))
                    .with_annotation(
                        Annotation::secondary(first_skipped_span).with_message("This is a skipped element..."),
                    );
            }

            context.collector.report_with_code(IssueCode::SkipInKeyedDestructuring, issue);

            impossible = true;
        }
    }

    if !has_keyed_elements && has_non_keyed_elements && !impossible {
        check_list_destructure_keys(context, target_span, source_expression, destructure_type);
    }

    for target_element in target_elements {
        match target_element {
            ArrayElement::KeyValue(key_value_element) => {
                key_value_element.key.analyze(context, block_context, artifacts)?;

                let index_type =
                    artifacts.get_expression_type(key_value_element.key).cloned().unwrap_or_else(get_mixed);

                let access_type = if null_source {
                    get_null()
                } else if impossible {
                    get_mixed()
                } else {
                    let access_type = get_array_target_type_given_index(
                        context,
                        block_context,
                        key_value_element.key.span(),
                        if let Some(source_expression) = source_expression {
                            source_expression.span()
                        } else {
                            target_span
                        },
                        None,
                        destructure_type,
                        &index_type,
                        false,
                        None,
                        None,
                        false,
                    );

                    if add_null { access_type.as_nullable() } else { access_type }
                };

                analyze_assignment(
                    context,
                    block_context,
                    artifacts,
                    None,
                    destructuring_target(key_value_element.value),
                    None,
                    None,
                    Some(access_type),
                )?;
            }
            ArrayElement::Value(value_element) => {
                let index_type = get_literal_int(last_index as i64);

                let access_type = if null_source {
                    get_null()
                } else if impossible {
                    get_mixed()
                } else {
                    let access_type = get_array_target_type_given_index(
                        context,
                        block_context,
                        target_span,
                        if let Some(source_expression) = source_expression {
                            source_expression.span()
                        } else {
                            target_span
                        },
                        Some(value_element.value.span()),
                        destructure_type,
                        &index_type,
                        false,
                        None,
                        None,
                        false,
                    );

                    if add_null { access_type.as_nullable() } else { access_type }
                };

                analyze_assignment(
                    context,
                    block_context,
                    artifacts,
                    None,
                    destructuring_target(value_element.value),
                    None,
                    None,
                    Some(access_type),
                )?;
            }
            ArrayElement::Variadic(variadic_element) => {
                context.collector.report_with_code(
                    IssueCode::SpreadInDestructuring,
                    Issue::error("Variadic unpacking (`...`) is not permitted in a destructuring assignment.")
                        .with_annotation(Annotation::primary(variadic_element.span()).with_message("This syntax is not allowed here"))
                        .with_note("The `...` operator can be used for argument unpacking in function calls or for spreading elements into a new array on the right-hand side of an expression, but not on the left-hand side of an assignment.")
                        .with_help("Remove the `...` operator. If you intend to capture remaining array elements, this must be done in a separate step."),
                );

                analyze_assignment(
                    context,
                    block_context,
                    artifacts,
                    None,
                    variadic_element.value,
                    None,
                    None,
                    Some(get_never()),
                )?;

                continue;
            }
            ArrayElement::Missing(_) => {}
        }

        last_index += 1;
    }

    Ok(())
}

fn check_list_destructure_keys<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    target_span: Span,
    source_expression: Option<&Expression<'arena>>,
    array_type: &TUnion,
) where
    A: Arena,
{
    let mut has_string_signal = false;
    let mut has_negative_signal = false;

    for atomic in array_type.types.iter() {
        let TAtomic::Array(array) = atomic else {
            continue;
        };

        let TArray::Keyed(keyed) = array else {
            continue;
        };

        let mut local_string_signal = false;
        let mut local_negative_signal = false;
        let mut has_non_negative_int_known_item = false;

        if let Some(known_items) = &keyed.known_items {
            for key in known_items.keys() {
                match key {
                    ArrayKey::String(_) => local_string_signal = true,
                    ArrayKey::Integer(i) if *i < 0 => local_negative_signal = true,
                    ArrayKey::Integer(_) => has_non_negative_int_known_item = true,
                    ArrayKey::ClassLikeConstant { .. } => {}
                }
            }
        }

        if let Some((key_type, _)) = &keyed.parameters {
            if key_type.has_string() {
                local_string_signal = true;
            }

            for key_atomic in key_type.types.iter() {
                if let TAtomic::Scalar(TScalar::Integer(int)) = key_atomic
                    && int.is_negative()
                {
                    local_negative_signal = true;
                }
            }
        }

        if !has_non_negative_int_known_item {
            has_string_signal |= local_string_signal;
            has_negative_signal |= local_negative_signal;
        }
    }

    if has_string_signal {
        let assigned_type_str = array_type.get_id();
        let mut issue = Issue::warning(format!(
            "List-style destructuring of a value with non-integer keys (`{assigned_type_str}`).",
        ))
        .with_annotation(
            Annotation::primary(target_span)
                .with_message("This list-style destructuring only reads keys `0`, `1`, `2`, ..."),
        );

        if let Some(source_expression) = source_expression {
            issue = issue.with_annotation(
                Annotation::secondary(source_expression.span())
                    .with_message(format!("...but this expression has type `{assigned_type_str}`")),
            );
        }

        issue = issue
            .with_note(
                "PHP list destructuring (`[$a, $b]`) reads only sequential integer keys; string keys are silently ignored and trigger \"undefined array key\" warnings at runtime.",
            )
            .with_help(
                "Use a keyed pattern like `['name' => $a, 'age' => $b]`, or convert the source to a list with `array_values(...)`.",
            );

        context.collector.report_with_code(IssueCode::ListDestructureStringKey, issue);
    }

    if has_negative_signal {
        let assigned_type_str = array_type.get_id();
        let mut issue = Issue::warning(format!(
            "List-style destructuring of a value with negative integer keys (`{assigned_type_str}`).",
        ))
        .with_annotation(
            Annotation::primary(target_span)
                .with_message("This list-style destructuring only reads keys `0`, `1`, `2`, ..."),
        );

        if let Some(source_expression) = source_expression {
            issue = issue.with_annotation(
                Annotation::secondary(source_expression.span())
                    .with_message(format!("...but this expression has type `{assigned_type_str}`")),
            );
        }

        issue = issue
            .with_note(
                "PHP list destructuring starts at key `0`; negative keys present in the source are silently ignored.",
            )
            .with_help(
                "Use a keyed pattern like `[-1 => $a, 0 => $b]` to capture the negative entry, or convert the source to a list with `array_values(...)`.",
            );

        context.collector.report_with_code(IssueCode::ListDestructureNegativeKey, issue);
    }
}

pub(crate) fn analyze_assignment_target<'ctx, 'arena, A>(
    expression: &Expression<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    match expression {
        Expression::Variable(Variable::Nested(nested)) => nested.variable.analyze(context, block_context, artifacts),
        Expression::Variable(Variable::Indirect(indirect)) => {
            indirect.expression.analyze(context, block_context, artifacts)
        }
        _ => Ok(()),
    }
}

fn analyze_assignment_target_indices<'ctx, 'arena, A>(
    expression: &Expression<'arena>,
    source_expression: &Expression<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let Expression::ArrayAccess(array_access) = expression else {
        return Ok(());
    };

    analyze_assignment_target_indices(array_access.array, source_expression, context, block_context, artifacts)?;

    if artifacts.get_expression_type(array_access.index).is_none()
        && !is_read_after(array_access.index, source_expression)
    {
        let was_inside_general_use = block_context.flags.inside_general_use();
        block_context.flags.set_inside_general_use(true);
        array_access.index.analyze(context, block_context, artifacts)?;
        block_context.flags.set_inside_general_use(was_inside_general_use);
    }

    Ok(())
}

fn is_boolean_logic(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> bool {
    match unwrap_expression(expression) {
        Expression::Binary(_)
        | Expression::UnaryPrefix(UnaryPrefix {
            operator:
                UnaryPrefixOperator::Not(_) | UnaryPrefixOperator::BoolCast(..) | UnaryPrefixOperator::BooleanCast(..),
            ..
        })
        | Expression::Construct(Construct::Isset(_) | Construct::Empty(_)) => true,
        Expression::Assignment(assignment) if matches!(assignment.operator, AssignmentOperator::Assign(_)) => {
            is_boolean_logic(assignment.rhs, artifacts)
        }
        _ => is_asserting_call(expression, artifacts),
    }
}

fn is_asserting_call(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> bool {
    let Expression::Call(call) = unwrap_expression(expression) else {
        return false;
    };
    let span = call.span();
    let range = (span.start.offset, span.end.offset);

    artifacts.if_true_assertions.contains_key(&range) || artifacts.if_false_assertions.contains_key(&range)
}

fn handle_assignment_with_boolean_logic<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &AnalysisArtifacts,
    variable_expression_id: Span,
    source_expression: &Expression<'arena>,
    variable_id: Word,
) where
    A: Arena,
{
    let mut source_expression = source_expression;
    while let Expression::Assignment(Assignment { lhs, operator: AssignmentOperator::Assign(_), rhs }) =
        unwrap_expression(source_expression)
        && matches!(lhs, Expression::Variable(Variable::Direct(target)) if variable_id.as_bytes() == target.name)
    {
        source_expression = rhs;
    }

    let assertion_context = context.get_assertion_context_from_block(block_context);
    let Some(right_clauses) = get_formula(
        source_expression.span(),
        source_expression.span(),
        source_expression,
        assertion_context,
        artifacts,
        &context.settings.algebra_thresholds(),
        context.settings.formula_size_threshold,
    ) else {
        // Complex clauses
        return;
    };

    // Negate the whole condition first: `!($node->x && $y)` says nothing of `$y` once `$node` is overwritten.
    let negated_clauses = negate_or_synthesize(
        &right_clauses,
        source_expression,
        assertion_context,
        artifacts,
        &context.settings.algebra_thresholds(),
        context.settings.formula_size_threshold,
    );

    let right_clauses =
        BlockContext::filter_clauses(context, variable_id, right_clauses.into_iter().map(Rc::new).collect(), None)
            .into_iter()
            .map(Rc::unwrap_or_clone)
            .collect::<Vec<_>>();
    let negated_clauses =
        BlockContext::filter_clauses(context, variable_id, negated_clauses.into_iter().map(Rc::new).collect(), None);

    let mut covered_variable_ids: WordSet = WordSet::default();
    covered_variable_ids.insert(variable_id);
    for clause in &right_clauses {
        for var in clause.possibilities.keys() {
            covered_variable_ids.insert(*var);
        }
    }

    block_context.parent_conflicting_clause_variables.retain(|var| !covered_variable_ids.contains(var));

    for (assertion, clauses) in [
        (Assertion::Falsy, right_clauses),
        (
            Assertion::Truthy,
            negated_clauses.into_iter().filter(|clause| !clause.wedge).map(Rc::unwrap_or_clone).collect(),
        ),
    ] {
        if clauses.is_empty() {
            continue;
        }

        let mut possibilities = AssertionMap::default();
        possibilities.insert(variable_id, AssertionMap::from_iter([(assertion.to_hash(), assertion)]));

        block_context.clauses.extend(
            disjoin_clauses(
                vec![Clause::new(possibilities, variable_expression_id, variable_expression_id, None, None, None)],
                clauses,
                source_expression.span(),
                &context.settings.algebra_thresholds(),
            )
            .into_iter()
            .map(Rc::new),
        );
    }
}

fn is_closure_expression<'arena>(expression: &'arena Expression<'arena>) -> bool {
    get_closure_expression_span(expression).is_some()
}

fn get_closure_expression_span<'arena>(expression: &'arena Expression<'arena>) -> Option<Span> {
    if let Expression::Parenthesized(parenthesized) = expression {
        return get_closure_expression_span(parenthesized.expression);
    }

    if matches!(expression, Expression::Closure(_)) { Some(expression.span()) } else { None }
}

fn get_closure_expression_type<'arena>(
    file: &mago_database::file::File,
    expression: &'arena Expression<'arena>,
) -> Option<TUnion> {
    let span = get_closure_expression_span(expression)?;

    Some(TUnion::from_atomic(TAtomic::Callable(TCallable::Alias(FunctionLikeIdentifier::for_closure(file, span)))))
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::settings::Settings;
    use crate::test_analysis;

    test_analysis! {
        name = test_var_docblock,
        code = indoc! {"
            <?php

            namespace Example;

            /**
             * @template T
             */
            class Suspension
            {
                /**
                 * @template S
                 *
                 * @return Suspension<S>
                 */
                public static function create(): Suspension
                {
                    return new self();
                }

                /**
                 * @param T $_value
                 */
                public function resume(mixed $_value): void
                {
                    exit(0);
                }

                /**
                 * @return T
                 *
                 * @psalm-suppress InvalidReturnType
                 */
                public function suspend(): mixed
                {
                    exit(0);
                }
            }

            /** @var Suspension<string> */
            $suspension = Suspension::create();
            $suspension->resume('Hello, World!');
            $value = $suspension->suspend();

            echo $value;
        "}
    }

    test_analysis! {
        name = test_var_docblock_override_narrow,
        code = indoc! {"
            <?php

            namespace Example;

            /**
             * @return scalar
             */
            function get_scalar() {
                return 'Hello, World!';
            }

            /** @var string */
            $scalar = get_scalar();
        "},
    }

    test_analysis! {
        name = test_var_docblock_override_widen,
        code = indoc! {"
            <?php

            /**
             * @return list<int>
             */
            function get_list(): array {
                return [1, 2, 3];
            }

            /** @var list<int|string> */
            $scalar = get_list();
        "},
    }

    test_analysis! {
        name = test_var_docblock_overridei,
        code = indoc! {"
            <?php

            /**
             * @return list<int>
             */
            function get_list(): array {
                return [1, 2, 3];
            }

            /** @var bool */
            $scalar = get_list();
        "},
        issues = [
            IssueCode::DocblockTypeMismatch,
        ]
    }

    test_analysis! {
        name = list_assignment,
        code = indoc! {"
            <?php

            /**
             * @return array{a: int, b: int}
             */
            function get_a_and_b(): array {
                return ['a' => 1, 'b' => 2];
            }

            /**
             * @return array{1, 2}
             */
            function get_tuple(): array {
                return [1, 2];
            }

            function list_assignment(): void {
                list($_a, $_b) = get_tuple();
                list('a' => $_a, 'b' => $_b) = get_a_and_b();
            }

            function array_assignment(): void {
                [$_a, $_b] = get_tuple();
                ['a' => $_a, 'b' => $_b] = get_a_and_b();
            }
        "}
    }

    test_analysis! {
        name = destructuring_shape,
        code = indoc! {"
            <?php

            /**
             * @return array{name: string, age: int, hobbies: list<string>}
             */
            function get_shape(): array
            {
                return [
                    'name' => 'John Doe',
                    'age' => 30,
                    'hobbies' => ['reading', 'gaming', 'hiking'],
                ];
            }

            /**
             * @param string $_string
             */
            function i_take_string(string $_string): void {}

            /**
             * @param int $_int
             */
            function i_take_int(int $_int): void {}

            /**
             * @param list<string> $_list
             */
            function i_take_list_of_strings(array $_list): void {}

            ['name' => $name, 'age' => $age, 'hobbies' => $hobbies] = get_shape();

            i_take_string($name); // OK
            i_take_int($age); // OK
            i_take_list_of_strings($hobbies); // OK
        "},
    }

    test_analysis! {
        name = destructuring_keyed_shape_to_variables,
        code = indoc! {"
            <?php
            /** @return array{name: string, age: int, hobbies: list<string>} */
            function get_user_shape(): array {
                return ['name' => 'John', 'age' => 30, 'hobbies' => ['coding']];
            }
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            /** @param int $_i */
            function i_take_int(int $_i): void {}
            /** @param list<string> $_l */
            function i_take_list_of_strings(array $_l): void {}

            ['name' => $name, 'age' => $age, 'hobbies' => $hobbies] = get_user_shape();

            i_take_string($name);
            i_take_int($age);
            i_take_list_of_strings($hobbies);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_list_to_variables,
        code = indoc! {"
            <?php
            /** @return list<string> */
            function get_simple_list(): array { return ['a', 'b', 'c']; }
            /** @param string $_s */
            function i_take_string(string $_s): void {}

            [$a, $b, $c] = get_simple_list();
            i_take_string($a);
            i_take_string($b);
            i_take_string($c);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_list_with_skipped_elements,
        code = indoc! {"
            <?php
            /** @param 'one' $_s */
            function i_take_one(string $_s): void {}
            /** @param 'three' $_s */
            function i_take_three(string $_s): void {}

            [$first, , $third] = ['one', 'two', 'three'];
            i_take_one($first);

            i_take_three($third);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_list_with_trailing_comma_skip,
        code = indoc! {"
            <?php
            /** @param 10 $_i */
            function i_take_ten(int $_i): void {}
            [$x, , ] = [10, 20, 30];
            i_take_ten($x);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_nested_list_within_keyed,
        code = indoc! {"
            <?php
            /** @return array{name: string, data: list<int>} */
            function get_shape_with_list(): array { return ['name' => 'test', 'data' => [10, 20]]; }
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            /** @param int $_i */
            function i_take_int(int $_i): void {}

            ['name' => $name, 'data' => [$val1, $val2]] = get_shape_with_list();
            i_take_string($name);
            i_take_int($val1);
            i_take_int($val2);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_nested_keyed_within_list,
        code = indoc! {"
            <?php
            /** @return list<array{id: int}> */
            function get_list_of_shapes(): array { return [['id' => 1], ['id' => 2]]; }
            /** @param int $_i */
            function i_take_int(int $_i): void {}

            [['id' => $firstId], ['id' => $secondId]] = get_list_of_shapes();
            i_take_int($firstId);
            i_take_int($secondId);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_empty_array_results_in_null,
        code = indoc! {"
            <?php
            /** @param null $_n */
            function i_take_null($_n): void {}
            [$d, $e] = [];
            i_take_null($d);
            i_take_null($e);
        "},
        issues = [
            IssueCode::MismatchedArrayIndex,
            IssueCode::MismatchedArrayIndex,
        ]
    }

    test_analysis! {
        name = destructuring_missing_keyed_element_results_in_null,
        code = indoc! {"
            <?php
            /** @param null $_n */
            function i_take_null($_n): void {}
            /** @return array{name: string} */
            function get_partial_shape(): array { return ['name' => 'test']; }

            ['name' => $name, 'age' => $age] = get_partial_shape();
            i_take_null($age);
        "},
        issues = [
            IssueCode::UndefinedStringArrayIndex,
        ]
    }

    test_analysis! {
        name = destructuring_list_with_fewer_elements_results_in_null,
        code = indoc! {"
            <?php
            /** @param null $_n */
            function i_take_null($_n): void {}
            /** @param int $_i */
            function i_take_int(int $_i): void {}

            [$a, $b] = [1];
            i_take_int($a);
            i_take_null($b);
        "},
        issues = [
            IssueCode::UndefinedIntArrayIndex,
        ]
    }

    test_analysis! {
        name = destructuring_list_syntax_basic,
        code = indoc! {"
            <?php
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            list($a, $b) = ['A', 'B'];
            i_take_string($a);
            i_take_string($b);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_list_syntax_with_skipped_elements,
        code = indoc! {"
            <?php
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            list($a, , $c) = ['A', 'B', 'C'];
            i_take_string($a);
            i_take_string($c);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_list_syntax_with_keyed_source,
        code = indoc! {"
            <?php
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            $source = [0 => 'a', 1 => 'b', 'key' => 'c'];
            list($a, $b) = $source;
            i_take_string($a);
            i_take_string($b);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_keyed_with_integer_keys,
        code = indoc! {"
            <?php
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            $source = [1 => 'one', 2 => 'two'];
            [1 => $val1, 2 => $val2] = $source;
            i_take_string($val1);
            i_take_string($val2);
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_empty_target_is_valid,
        code = indoc! {"
            <?php
            [] = [1, 2, 3]; // This is valid syntax, should produce no errors.
        "},
        issues = []
    }

    test_analysis! {
        name = destructuring_keyed_from_list_source,
        code = indoc! {r#"
            <?php
            /** @return list<string> */
            function get_list(): array { return ["a", "b"]; }
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            [0 => $valA, 1 => $valB] = get_list();
            i_take_string($valA);
            i_take_string($valB);
        "#},
        issues = []
    }

    test_analysis! {
        name = destructuring_list_from_typed_array,
        settings = Settings {
            allow_possibly_undefined_array_keys: false,
            ..Default::default()
        },
        code = indoc! {"
            <?php

            /** @param array<int, float> $source */
            function test_typed_source(array $source): void {
                [$a, $b] = $source;
                /** @param float $_f */
                function i_take_float(float $_f): void {}
                i_take_float($a);
                i_take_float($b);
            }
        "},
        issues = [
            IssueCode::PossiblyUndefinedIntArrayIndex,
            IssueCode::PossiblyUndefinedIntArrayIndex,
        ]
    }

    test_analysis! {
        name = destructuring_list_from_typed_array_with_undefined_keys,
        settings = Settings {
            allow_possibly_undefined_array_keys: true,
            ..Default::default()
        },
        code = indoc! {"
            <?php

            /** @param array<int, float> $source */
            function test_typed_source(array $source): void {
                [$a, $b] = $source;
                /** @param float $_f */
                function i_take_float(float $_f): void {}
                i_take_float($a);
                i_take_float($b);
            }
        "},
    }

    test_analysis! {
        name = expression_is_too_complex,
        code = indoc! {"
            <?php

            function is_special_case(int $id, int $count, float $score, float $threshold, bool $is_active, bool $is_admin, string $name, string $role, string $permission, string $category): bool {
                $result = (
                    ($id > 1000 && $count < 5 || $score >= 99.5 && $threshold < $score || $name === 'azjezz' && $role !== 'guest') &&
                    ($is_active && !$is_admin || $permission === 'write' && ($category === 'critical' || $category === 'urgent')) ||
                    !($count === 0 || $id < 0) && (
                        $role === 'admin' && $is_admin ||
                        $name !== 'guest' && $permission !== 'none' ||
                        ($score - $threshold) > 5.0 && $count > 1
                    ) && (
                        $category === 'general' || $category === 'special' ||
                        ($is_active && $is_admin && $id % 2 === 0) ||
                        ($name !== 'system' && $role !== 'user' && $score < 50.0)
                    ) || (
                        $id < 0 && $count > 100 ||
                        ($score < 10.0 && $threshold > 20.0) ||
                        ($is_active && $is_admin && $name === 'root') ||
                        ($role === 'guest' && $permission === 'read' && $category === 'public')
                    )
                );

                return $result;
            }
        "},
        issues = [
            IssueCode::ExpressionIsTooComplex,
        ]
    }
}
