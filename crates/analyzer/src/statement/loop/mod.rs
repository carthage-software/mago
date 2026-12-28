use std::cell::Cell;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Arc;

use foldhash::HashSet;

use mago_algebra::AssertionMap;
use mago_algebra::clause::Clause;
use mago_algebra::find_satisfying_assignments;
use mago_algebra::find_satisfying_assignments_iter;
use mago_allocator::Arena;
use mago_reporting::IssueCollection;

use mago_algebra::saturate_shared_clauses;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::derived::TDerived;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combine_union_types_preserving_array_shapes;
use mago_codex::ttype::combine_union_types_rc;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_iterable_parameters;
use mago_codex::ttype::get_iterator_method_return_type;
use mago_codex::ttype::get_literal_string;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::get_specialized_template_type;
use mago_codex::ttype::get_string;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::AssignmentOperator;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Break;
use mago_syntax::cst::Conditional;
use mago_syntax::cst::DirectVariable;
use mago_syntax::cst::DoWhile;
use mago_syntax::cst::Expression;
use mago_syntax::cst::For;
use mago_syntax::cst::Foreach;
use mago_syntax::cst::Literal;
use mago_syntax::cst::LiteralInteger;
use mago_syntax::cst::Node;
use mago_syntax::cst::Statement;
use mago_syntax::cst::Switch;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_syntax::cst::While;
use mago_syntax::walker::MutWalker;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::analyze_statements;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::CheckpointAction;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::assertion::AssertionContext;
use crate::context::block::BlockContext;
use crate::context::block::BreakContext;
use crate::context::block::PossiblyThrownGenericException;
use crate::context::scope::control_action::ControlAction;
use crate::context::scope::finally_scope::FinallyJump;
use crate::context::scope::loop_scope::LoopScope;
use crate::context::scope::var_has_root;
use crate::context::utils::inherit_branch_context_properties;
use crate::context::utils::merge_older_assignments;
use crate::context::utils::merge_older_ids;
use crate::error::AnalysisError;
use crate::formula::get_formula;
use crate::formula::negate_or_synthesize;
use crate::reconciler::reconcile_keyed_types;
use crate::statement::r#loop::assignment_map_visitor::get_assignment_map;
use crate::statement::r#loop::cleaner::clean_expression;
use crate::statement::r#loop::cleaner::clean_nodes;
use crate::utils::docblock::docblock_variant;
use crate::utils::exception::get_throw_type_atomics;
use crate::utils::exception::get_throw_type_object_names;
use crate::utils::exception::is_structural_throw_type;
use crate::utils::misc::unwrap_expression;

pub(crate) mod assignment_map_visitor;
mod cleaner;
mod convergence;
pub(crate) mod memo;

pub mod r#break;
pub mod r#continue;
pub mod r#do;
pub mod r#for;
pub mod foreach;
pub mod r#while;

const MAX_ITERATOR_PROTOCOL_RECURSION_DEPTH: usize = 64;

pub fn parse_control_flow_level<'ctx, 'arena, A>(
    level: Option<&Expression<'arena>>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    code: IssueCode,
    message: &str,
) -> Result<u64, AnalysisError>
where
    A: Arena,
{
    let Some(expression) = level else {
        return Ok(1);
    };

    if let Expression::Literal(Literal::Integer(LiteralInteger { value: Some(integer_value), .. })) = expression {
        return Ok(*integer_value);
    }

    expression.analyze(context, block_context, artifacts)?;

    context.collector.report_with_code(
        code,
        Issue::error(message.to_string()).with_annotation(Annotation::primary(expression.span()).with_message(
            format!(
                "Expected an integer literal here, found an expression of type `{}`.",
                artifacts
                    .get_expression_type(expression)
                    .map_or_else(|| "unknown".to_string(), |union| union.get_id().to_string())
            ),
        )),
    );

    Ok(1)
}

pub(crate) fn record_jump<A>(
    context: &Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    artifacts: &mut AnalysisArtifacts,
    target_index: usize,
    is_continue: bool,
) where
    A: Arena,
{
    if let Some(finally_scope) = block_context.finally_scope.as_ref() {
        let mut finally_scope = finally_scope.borrow_mut();
        for (variable_id, variable_type) in &block_context.locals {
            if let Some(finally_type) = finally_scope.locals.get_mut(variable_id) {
                *finally_type = Rc::new(combine_union_types(
                    finally_type,
                    variable_type,
                    context.codebase,
                    CombinerOptions::default(),
                ));
            } else {
                finally_scope.locals.insert(*variable_id, Rc::clone(variable_type));
            }
        }

        if target_index < finally_scope.break_depth {
            finally_scope.jumps.push(FinallyJump { target_index, is_continue, locals: block_context.locals.clone() });

            return;
        }
    }

    if is_continue {
        r#continue::record_continue(context, block_context, artifacts, target_index);
    } else {
        r#break::record_break(context, block_context, artifacts, target_index);
    }
}

fn get_ordinal_string(n: usize) -> String {
    match n {
        1 => "first".to_string(),
        2 => "second".to_string(),
        3 => "third".to_string(),
        4 => "fourth".to_string(),
        5 => "fifth".to_string(),
        _ => {
            let suffix = match n % 10 {
                1 if n % 100 != 11 => "st",
                2 if n % 100 != 12 => "nd",
                3 if n % 100 != 13 => "rd",
                _ => "th",
            };

            format!("{n}{suffix}")
        }
    }
}

fn analyze_for_or_while_loop<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    initializations: &'ast [&'arena Expression<'arena>],
    conditions: &'ast [&'arena Expression<'arena>],
    increments: &'ast [&'arena Expression<'arena>],
    statements: &'ast [Statement<'arena>],
    span: Span,
    infinite_loop: bool,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let pre_assigned_var_ids = block_context.assigned_variable_ids.clone();
    block_context.assigned_variable_ids.clear();
    for initialization_expression in initializations {
        initialization_expression.analyze(context, block_context, artifacts)?;
    }

    merge_older_assignments(&mut block_context.assigned_variable_ids, pre_assigned_var_ids);

    let mut loop_block_context = block_context.clone();
    loop_block_context.flags.set_inside_loop(true);
    loop_block_context.break_types.push(BreakContext::Loop(span));
    let previous_loop_bounds = loop_block_context.loop_bounds;
    loop_block_context.loop_bounds = span.to_offset_tuple();

    let mut loop_scope = LoopScope::new(span, block_context.locals.clone(), None);
    loop_scope.variables_possibly_in_scope =
        if infinite_loop { block_context.variables_possibly_in_scope.clone() } else { WordSet::default() };

    let (inner_loop_block_context, loop_scope) = analyze(
        context,
        statements,
        conditions,
        increments.to_vec(),
        loop_scope,
        &mut loop_block_context,
        block_context,
        artifacts,
        false,
        infinite_loop,
    )?;

    loop_block_context.loop_bounds = previous_loop_bounds;

    let always_enters_loop = infinite_loop || loop_scope.truthy_pre_conditions;

    if loop_scope.condition_always_false {
        if let Some(condition) = conditions.last() {
            let condition_type = artifacts.get_expression_type(*condition);
            let type_id = condition_type.map(|t| t.get_id()).unwrap_or_else(|| mago_word::word("false"));

            let (code, issue) = docblock_variant(
                IssueCode::ImpossibleCondition,
                Issue::warning(format!("This loop condition (type `{type_id}`) will always evaluate to false."))
                    .with_annotation(
                        Annotation::primary(condition.span())
                            .with_message("This condition is always false, the loop body will never execute"),
                    )
                    .with_help("Check the logic of this loop condition. The loop body is unreachable."),
                condition_type.is_some_and(|condition_type| condition_type.from_docblock()),
            );
            context.collector.report_with_code(code, issue);
        }
    }

    let marks_new_keys = always_enters_loop && !infinite_loop;
    let pre_loop_variables =
        if marks_new_keys { loop_scope.parent_context_variables.clone() } else { WordMap::default() };

    inherit_loop_block_context(
        context,
        block_context,
        loop_block_context,
        inner_loop_block_context,
        loop_scope,
        always_enters_loop,
        infinite_loop,
    );

    if marks_new_keys {
        for (variable_id, variable_type) in block_context.locals.iter_mut() {
            let previous_type = pre_loop_variables.get(variable_id);
            if previous_type.is_some_and(|previous_type| Rc::ptr_eq(previous_type, variable_type)) {
                continue;
            }

            let mut union = (**variable_type).clone();
            if mark_new_array_keys_definite(&mut union, previous_type.map(|previous_type| &**previous_type)) {
                *variable_type = Rc::new(union);
            }
        }
    }

    Ok(())
}

fn inherit_loop_block_context<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    loop_block_context: BlockContext<'ctx>,
    inner_loop_block_context: BlockContext<'ctx>,
    loop_scope: LoopScope,
    always_enters_loop: bool,
    known_infinite_loop: bool,
) where
    A: Arena,
{
    let has_break = loop_scope.final_actions.contains(ControlAction::Break);
    let has_continue = loop_scope.final_actions.contains(ControlAction::Continue);
    let has_break_or_continue = has_break || has_continue;
    let body_always_ends =
        always_enters_loop && !has_break_or_continue && inner_loop_block_context.flags.has_returned();
    let can_leave_loop = (!known_infinite_loop || has_break) && !body_always_ends;

    inherit_branch_context_properties(context, block_context, &inner_loop_block_context);

    if can_leave_loop {
        if !always_enters_loop {
            if loop_scope.condition_always_false {
                for (variable, pre_loop_type) in &loop_scope.parent_context_variables {
                    block_context.locals.insert(*variable, Rc::clone(pre_loop_type));
                }
            }

            block_context.variables_possibly_in_scope.extend(inner_loop_block_context.locals.keys().copied());
        } else {
            for (variable, variable_type) in &inner_loop_block_context.locals {
                let (variable, variable_type) = (*variable, Rc::clone(variable_type));
                if !has_break_or_continue {
                    block_context.locals.insert(variable, variable_type);
                    continue;
                }

                // A variable the loop defines and a break leaves undefined is handled with the breaks below.
                if has_break
                    && !loop_scope.parent_context_variables.contains_key(&variable)
                    && !loop_scope
                        .variables_defined_at_every_break
                        .as_ref()
                        .is_some_and(|defined_at_every_break| defined_at_every_break.contains(&variable))
                {
                    continue;
                }

                if let Some(possible_type) = loop_scope.possibly_defined_loop_parent_variables.get(&variable) {
                    block_context.locals.insert(
                        variable,
                        if known_infinite_loop {
                            Rc::clone(possible_type)
                        } else {
                            Rc::new(ttype::combine_union_types(
                                &variable_type,
                                possible_type,
                                context.codebase,
                                CombinerOptions::default(),
                            ))
                        },
                    );
                } else if !has_break && !loop_scope.parent_context_variables.contains_key(&variable) {
                    let variable_type = match loop_scope.possibly_defined_loop_variables.get(&variable) {
                        Some(continue_type) => Rc::new(ttype::combine_union_types(
                            &variable_type,
                            continue_type,
                            context.codebase,
                            CombinerOptions::default(),
                        )),
                        None => variable_type,
                    };

                    if loop_scope
                        .variables_defined_at_every_continue
                        .as_ref()
                        .is_some_and(|defined_at_every_continue| defined_at_every_continue.contains(&variable))
                    {
                        block_context.locals.insert(variable, variable_type);
                    } else if !variable.is_access_path() {
                        let mut variable_type = Rc::unwrap_or_clone(variable_type);
                        variable_type.set_possibly_undefined(true, None);
                        block_context.locals.insert(variable, Rc::new(variable_type));
                        block_context.possibly_undefined_variable_ids.insert(variable);
                    }
                }
            }
        }

        // A loop that is always entered and whose body never reaches its end is only left after a `continue`.
        if always_enters_loop
            && !has_break
            && !loop_scope.body_end_is_reached
            && let Some(defined_at_every_continue) = &loop_scope.variables_defined_at_every_continue
        {
            for (variable, continue_type) in &loop_scope.possibly_defined_loop_variables {
                if defined_at_every_continue.contains(variable)
                    && !loop_scope.parent_context_variables.contains_key(variable)
                    && block_context.locals.get(variable).is_none_or(|existing| existing.possibly_undefined())
                {
                    block_context.locals.insert(*variable, Rc::clone(continue_type));
                    block_context.possibly_undefined_variable_ids.remove(variable);
                    block_context.variables_possibly_in_scope.insert(*variable);
                }
            }
        }

        if has_break && known_infinite_loop {
            for (variable, variable_type) in &loop_scope.possibly_redefined_loop_parent_variables {
                if block_context.locals.contains_key(variable) {
                    block_context.locals.insert(*variable, Rc::clone(variable_type));
                }
            }
        }

        if has_break {
            for (variable, variable_type) in &loop_scope.possibly_defined_loop_parent_variables {
                if block_context.locals.contains_key(variable) || variable.is_access_path() {
                    continue;
                }

                let exit_type = inner_loop_block_context
                    .locals
                    .get(variable)
                    .filter(|_| !known_infinite_loop && loop_scope.variables_defined_by_condition.contains(variable));
                let always_defined = (known_infinite_loop || exit_type.is_some())
                    && loop_scope
                        .variables_defined_at_every_break
                        .as_ref()
                        .is_some_and(|defined_at_every_break| defined_at_every_break.contains(variable));

                if always_defined {
                    block_context.locals.insert(
                        *variable,
                        match exit_type {
                            Some(exit_type) => combine_union_types_rc(
                                exit_type,
                                variable_type,
                                context.codebase,
                                CombinerOptions::default(),
                            ),
                            None => Rc::clone(variable_type),
                        },
                    );
                } else {
                    let mut variable_type = (**variable_type).clone();
                    variable_type.set_possibly_undefined(true, None);
                    block_context.locals.insert(*variable, Rc::new(variable_type));
                    block_context.possibly_undefined_variable_ids.insert(*variable);
                }

                block_context.variables_possibly_in_scope.insert(*variable);
            }
        }

        if !always_enters_loop {
            for (variable, variable_type) in inner_loop_block_context.locals {
                if variable.is_access_path() {
                    continue;
                }

                let variable_type = match loop_scope.possibly_defined_loop_variables.get(&variable) {
                    Some(continue_type) if !loop_scope.parent_context_variables.contains_key(&variable) => {
                        combine_union_types_rc(
                            &variable_type,
                            continue_type,
                            context.codebase,
                            CombinerOptions::default(),
                        )
                    }
                    _ => variable_type,
                };

                if let Some(break_type) = block_context.locals.get(&variable) {
                    if has_break
                        && !loop_scope.parent_context_variables.contains_key(&variable)
                        && !loop_scope.variables_defined_by_condition.contains(&variable)
                    {
                        let mut combined = ttype::combine_union_types(
                            break_type,
                            &variable_type,
                            context.codebase,
                            CombinerOptions::default(),
                        );
                        combined.set_possibly_undefined(true, None);
                        block_context.locals.insert(variable, Rc::new(combined));
                    }

                    continue;
                }

                if loop_scope.variables_defined_by_condition.contains(&variable) {
                    block_context.locals.insert(variable, variable_type);
                    continue;
                }

                let mut variable_type = Rc::unwrap_or_clone(variable_type);
                variable_type.set_possibly_undefined(true, None);
                block_context.locals.insert(variable, Rc::new(variable_type));
                block_context.possibly_undefined_variable_ids.insert(variable);
            }

            for (variable, continue_type) in &loop_scope.possibly_defined_loop_variables {
                if block_context.locals.contains_key(variable) || variable.is_access_path() {
                    continue;
                }

                let mut variable_type = (**continue_type).clone();
                variable_type.set_possibly_undefined(true, None);
                block_context.locals.insert(*variable, Rc::new(variable_type));
                block_context.possibly_undefined_variable_ids.insert(*variable);
                block_context.variables_possibly_in_scope.insert(*variable);
            }
        }
    } else {
        block_context.control_actions.insert(ControlAction::End);
        block_context.flags.set_has_returned(true);
    }

    if always_enters_loop {
        for (variable, variable_type) in &block_context.locals {
            if !variable_type.possibly_undefined()
                && !loop_scope.parent_context_variables.contains_key(variable)
                && !variable.is_access_path()
            {
                block_context.assigned_variable_ids.entry(*variable).or_insert(loop_scope.span.start.offset);
            }
        }
    }

    if can_leave_loop {
        block_context.variables_possibly_in_scope.extend(loop_block_context.variables_possibly_in_scope);
        block_context.possibly_assigned_variable_ids.extend(loop_block_context.possibly_assigned_variable_ids);
    } else {
        block_context.variables_possibly_in_scope = loop_scope.variables_possibly_in_scope;
    }
}

#[derive(Debug, Clone, Copy)]
enum ConstantValue<'arena> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(&'arena [u8]),
    EmptyArray,
}

impl ConstantValue<'_> {
    fn is_truthy(self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(b) => b,
            Self::Int(i) => i != 0,
            Self::Float(f) => f != 0.0,
            Self::String(s) => !s.is_empty() && s != b"0",
            Self::EmptyArray => false,
        }
    }

    fn as_f64(self) -> Option<f64> {
        match self {
            Self::Int(i) => Some(i as f64),
            Self::Float(f) => Some(f),
            _ => None,
        }
    }

    fn identical(self, other: Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::EmptyArray, Self::EmptyArray) => true,
            _ => false,
        }
    }
}

fn eval_constant_expression<'arena>(expression: &Expression<'arena>) -> Option<ConstantValue<'arena>> {
    match unwrap_expression(expression) {
        Expression::Literal(literal) => match literal {
            Literal::Null(_) => Some(ConstantValue::Null),
            Literal::True(_) => Some(ConstantValue::Bool(true)),
            Literal::False(_) => Some(ConstantValue::Bool(false)),
            Literal::Integer(LiteralInteger { value: Some(v), .. }) => i64::try_from(*v).ok().map(ConstantValue::Int),
            Literal::Float(f) => Some(ConstantValue::Float(*f.value)),
            Literal::String(s) => s.value.map(ConstantValue::String),
            _ => None,
        },
        Expression::ConstantAccess(access) => {
            let name = access.name.value().trim_prefix(b"\\");
            if name.eq_ignore_ascii_case(b"true") {
                Some(ConstantValue::Bool(true))
            } else if name.eq_ignore_ascii_case(b"false") {
                Some(ConstantValue::Bool(false))
            } else if name.eq_ignore_ascii_case(b"null") {
                Some(ConstantValue::Null)
            } else {
                None
            }
        }
        Expression::Array(array) if array.elements.is_empty() => Some(ConstantValue::EmptyArray),
        Expression::LegacyArray(array) if array.elements.is_empty() => Some(ConstantValue::EmptyArray),
        Expression::UnaryPrefix(UnaryPrefix { operator, operand }) => {
            let val = eval_constant_expression(operand)?;
            match operator {
                UnaryPrefixOperator::Not(_) => Some(ConstantValue::Bool(!val.is_truthy())),
                UnaryPrefixOperator::BoolCast(_, _) | UnaryPrefixOperator::BooleanCast(_, _) => {
                    Some(ConstantValue::Bool(val.is_truthy()))
                }
                UnaryPrefixOperator::Plus(_) => match val {
                    ConstantValue::Int(i) => Some(ConstantValue::Int(i)),
                    ConstantValue::Float(f) => Some(ConstantValue::Float(f)),
                    ConstantValue::Bool(b) => Some(ConstantValue::Int(i64::from(b))),
                    ConstantValue::Null => Some(ConstantValue::Int(0)),
                    ConstantValue::String(_) | ConstantValue::EmptyArray => None,
                },
                UnaryPrefixOperator::Negation(_) => match val {
                    ConstantValue::Int(i) => i.checked_neg().map(ConstantValue::Int),
                    ConstantValue::Float(f) => Some(ConstantValue::Float(-f)),
                    ConstantValue::Bool(b) => Some(ConstantValue::Int(-i64::from(b))),
                    ConstantValue::Null => Some(ConstantValue::Int(0)),
                    ConstantValue::String(_) | ConstantValue::EmptyArray => None,
                },
                UnaryPrefixOperator::BitwiseNot(_) => match val {
                    ConstantValue::Int(i) => Some(ConstantValue::Int(!i)),
                    _ => None,
                },
                UnaryPrefixOperator::IntCast(_, _) | UnaryPrefixOperator::IntegerCast(_, _) => match val {
                    ConstantValue::Int(i) => Some(ConstantValue::Int(i)),
                    ConstantValue::Bool(b) => Some(ConstantValue::Int(i64::from(b))),
                    ConstantValue::Null => Some(ConstantValue::Int(0)),
                    _ => None,
                },
                _ => None,
            }
        }
        Expression::Binary(Binary { operator, lhs, rhs }) => match operator {
            BinaryOperator::And(_) | BinaryOperator::LowAnd(_) => {
                let lhs_val = eval_constant_expression(lhs)?;
                if !lhs_val.is_truthy() {
                    return Some(ConstantValue::Bool(false));
                }
                let rhs_val = eval_constant_expression(rhs)?;
                Some(ConstantValue::Bool(rhs_val.is_truthy()))
            }
            BinaryOperator::Or(_) | BinaryOperator::LowOr(_) => {
                let lhs_val = eval_constant_expression(lhs)?;
                if lhs_val.is_truthy() {
                    return Some(ConstantValue::Bool(true));
                }
                let rhs_val = eval_constant_expression(rhs)?;
                Some(ConstantValue::Bool(rhs_val.is_truthy()))
            }
            BinaryOperator::LowXor(_) => {
                let lhs_val = eval_constant_expression(lhs)?;
                let rhs_val = eval_constant_expression(rhs)?;
                Some(ConstantValue::Bool(lhs_val.is_truthy() ^ rhs_val.is_truthy()))
            }
            BinaryOperator::NullCoalesce(_) => {
                let lhs_val = eval_constant_expression(lhs)?;
                if matches!(lhs_val, ConstantValue::Null) { eval_constant_expression(rhs) } else { Some(lhs_val) }
            }
            BinaryOperator::Addition(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) => a.checked_add(b).map(ConstantValue::Int),
                (a, b) => Some(ConstantValue::Float(a.as_f64()? + b.as_f64()?)),
            },
            BinaryOperator::Subtraction(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) => a.checked_sub(b).map(ConstantValue::Int),
                (a, b) => Some(ConstantValue::Float(a.as_f64()? - b.as_f64()?)),
            },
            BinaryOperator::Multiplication(_) => {
                match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                    (ConstantValue::Int(a), ConstantValue::Int(b)) => a.checked_mul(b).map(ConstantValue::Int),
                    (a, b) => Some(ConstantValue::Float(a.as_f64()? * b.as_f64()?)),
                }
            }
            BinaryOperator::Division(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) if b != 0 => {
                    if a.checked_rem(b) == Some(0) {
                        a.checked_div(b).map(ConstantValue::Int)
                    } else {
                        Some(ConstantValue::Float(a as f64 / b as f64))
                    }
                }
                (a, b) => {
                    let bf = b.as_f64()?;
                    if bf == 0.0 { None } else { Some(ConstantValue::Float(a.as_f64()? / bf)) }
                }
            },
            BinaryOperator::Modulo(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) if b != 0 => a.checked_rem(b).map(ConstantValue::Int),
                _ => None,
            },
            BinaryOperator::Exponentiation(_) => {
                match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                    (ConstantValue::Int(a), ConstantValue::Int(b)) => {
                        u32::try_from(b).ok().and_then(|exp| a.checked_pow(exp)).map(ConstantValue::Int)
                    }
                    _ => None,
                }
            }
            BinaryOperator::BitwiseAnd(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) => Some(ConstantValue::Int(a & b)),
                _ => None,
            },
            BinaryOperator::BitwiseOr(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) => Some(ConstantValue::Int(a | b)),
                _ => None,
            },
            BinaryOperator::BitwiseXor(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) => Some(ConstantValue::Int(a ^ b)),
                _ => None,
            },
            BinaryOperator::LeftShift(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) => {
                    u32::try_from(b).ok().and_then(|s| a.checked_shl(s)).map(ConstantValue::Int)
                }
                _ => None,
            },
            BinaryOperator::RightShift(_) => match (eval_constant_expression(lhs)?, eval_constant_expression(rhs)?) {
                (ConstantValue::Int(a), ConstantValue::Int(b)) => {
                    u32::try_from(b).ok().and_then(|s| a.checked_shr(s)).map(ConstantValue::Int)
                }
                _ => None,
            },
            BinaryOperator::Identical(_) => {
                Some(ConstantValue::Bool(eval_constant_expression(lhs)?.identical(eval_constant_expression(rhs)?)))
            }
            BinaryOperator::NotIdentical(_) => {
                Some(ConstantValue::Bool(!eval_constant_expression(lhs)?.identical(eval_constant_expression(rhs)?)))
            }
            BinaryOperator::LessThan(_) => {
                let (a, b) = (eval_constant_expression(lhs)?.as_f64()?, eval_constant_expression(rhs)?.as_f64()?);
                Some(ConstantValue::Bool(a < b))
            }
            BinaryOperator::LessThanOrEqual(_) => {
                let (a, b) = (eval_constant_expression(lhs)?.as_f64()?, eval_constant_expression(rhs)?.as_f64()?);
                Some(ConstantValue::Bool(a <= b))
            }
            BinaryOperator::GreaterThan(_) => {
                let (a, b) = (eval_constant_expression(lhs)?.as_f64()?, eval_constant_expression(rhs)?.as_f64()?);
                Some(ConstantValue::Bool(a > b))
            }
            BinaryOperator::GreaterThanOrEqual(_) => {
                let (a, b) = (eval_constant_expression(lhs)?.as_f64()?, eval_constant_expression(rhs)?.as_f64()?);
                Some(ConstantValue::Bool(a >= b))
            }
            BinaryOperator::Spaceship(_) => {
                let (a, b) = (eval_constant_expression(lhs)?.as_f64()?, eval_constant_expression(rhs)?.as_f64()?);
                a.partial_cmp(&b).map(|ord| ConstantValue::Int(ord as i64))
            }
            _ => None,
        },
        Expression::Conditional(Conditional { condition, then, r#else, .. }) => {
            let cond = eval_constant_expression(condition)?;
            if cond.is_truthy() {
                match then {
                    Some(then_expr) => eval_constant_expression(then_expr),
                    None => Some(cond),
                }
            } else {
                eval_constant_expression(r#else)
            }
        }
        _ => None,
    }
}

pub(crate) fn is_constant_falsy(condition: &Expression<'_>) -> bool {
    eval_constant_expression(condition).is_some_and(|value| !value.is_truthy())
}

#[allow(clippy::similar_names)]
fn analyze<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    statements: &'ast [Statement<'arena>],
    pre_conditions: &[&'ast Expression<'arena>],
    post_expressions: Vec<&'ast Expression<'arena>>,
    mut loop_scope: LoopScope,
    loop_context: &mut BlockContext<'ctx>,
    loop_parent_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    is_do: bool,
    always_enters_loop: bool,
) -> Result<(BlockContext<'ctx>, LoopScope), AnalysisError>
where
    A: Arena,
{
    let always_enters_loop = Cell::new(always_enters_loop);

    let (mut assignment_map, first_variable_id, contains_loop) =
        get_assignment_map(pre_conditions, &post_expressions, statements);
    let assignment_depth_limit = match context.settings.loop_assignment_depth_threshold as usize {
        limit if limit > 1 && (contains_loop || loop_parent_context.flags.inside_loop()) => limit - 1,
        limit => limit,
    };
    let assignment_depth = if let Some(first_variable_id) = first_variable_id {
        get_assignment_map_depth(first_variable_id, &mut assignment_map, assignment_depth_limit)
    } else {
        0
    };

    let mut always_assigned_before_loop_body_variables = WordSet::default();

    let mut pre_condition_clauses = Vec::new();

    let codebase = context.codebase;

    if pre_conditions.is_empty() {
        always_assigned_before_loop_body_variables =
            BlockContext::get_new_or_updated_locals(loop_parent_context, loop_context);
        always_assigned_before_loop_body_variables.extend(loop_scope.header_assigned_variables.iter().copied());
    } else {
        let assertion_context = context.get_assertion_context_from_block(loop_context);

        let mut complex_conditions = vec![];
        let (leading_conditions, pre_conditions) = pre_conditions.split_at(pre_conditions.len() - 1);
        pre_condition_clauses.extend(leading_conditions.iter().map(|_| vec![]));
        for pre_condition in pre_conditions {
            let condition_span = pre_condition.span();
            let clauses = get_formula(
                condition_span,
                condition_span,
                pre_condition,
                assertion_context,
                artifacts,
                &context.settings.algebra_thresholds(),
                context.settings.formula_size_threshold,
            )
            .unwrap_or_else(|| {
                complex_conditions.push(condition_span);

                vec![]
            });

            pre_condition_clauses.push(clauses);
        }

        let statements_span = match (statements.first(), statements.last()) {
            (Some(first), Some(last)) => Some(first.span().join(last.span())),
            _ => None,
        };

        if let Some(statements_span) = statements_span {
            for complex_condition in complex_conditions {
                context.collector.report_with_code(
                    IssueCode::ConditionIsTooComplex,
                    Issue::warning("Loop condition is too complex for precise type analysis.")
                        .with_annotation(
                            Annotation::primary(complex_condition)
                                .with_message("This loop condition is too complex for the analyzer to fully understand"),
                        )
                        .with_annotation(
                            Annotation::secondary(statements_span)
                                .with_message("Type inference within the loop statement(s) may be inaccurate as a result"),
                        )
                        .with_note(
                            "The analyzer limits the number of logical paths it explores for a single condition to prevent performance issues."
                        )
                        .with_note(
                            "Because this limit was exceeded, type assertions from the condition may not be applied correctly, which can affect variable types on subsequent loop iterations."
                        )
                        .with_help(
                            "Consider refactoring this complex condition into a simpler expression or breaking it down into intermediate boolean variables before the loop.",
                        ),
                );
            }
        }
    }

    let final_actions = ControlAction::from_statements(statements.iter().collect(), vec![], Some(artifacts), true);
    let does_always_break = final_actions.len() == 1 && final_actions.contains(ControlAction::Break);
    let body_end_is_reached = final_actions.contains(ControlAction::None);

    let mut continue_context;
    let mut inner_do_context = None;

    let mut pre_conditions_applied = false;

    let runs_once = is_do && pre_conditions.iter().all(|condition| is_constant_falsy(condition));

    if assignment_depth == 0 || does_always_break || runs_once {
        continue_context = loop_context.clone();

        artifacts.set_loop_scope(loop_scope.clone());
        for (condition_offset, pre_condition) in pre_conditions.iter().enumerate().filter(|_| !is_do) {
            let Some(clauses) = pre_condition_clauses.get_mut(condition_offset) else {
                continue;
            };

            apply_pre_condition_to_loop_context(
                context,
                pre_condition,
                clauses,
                &mut continue_context,
                loop_parent_context,
                artifacts,
                is_do,
                !pre_conditions_applied,
                condition_offset + 1 == pre_conditions.len(),
            )?;
        }

        pre_conditions_applied = !is_do;
        if !pre_conditions.is_empty() && !is_do {
            // SAFETY: `artifacts.loop_scope` is set to `Some(loop_scope)` immediately before entering
            // this branch (it was placed there for the pre-condition analysis), so taking it now is sound.
            loop_scope = unsafe { artifacts.take_loop_scope_unchecked() };
            if loop_scope.truthy_pre_conditions {
                always_enters_loop.set(true);
            }

            artifacts.set_loop_scope(loop_scope.clone());
        }

        analyze_statements(statements, context, &mut continue_context, artifacts)?;

        // A do-while condition runs after the body, so it sees what the body narrowed.
        if is_do && continue_context.flags.has_returned() {
            pre_conditions_applied = true;
        } else if is_do {
            for (condition_offset, pre_condition) in pre_conditions.iter().enumerate() {
                let Some(clauses) = pre_condition_clauses.get_mut(condition_offset) else {
                    continue;
                };

                apply_pre_condition_to_loop_context(
                    context,
                    pre_condition,
                    clauses,
                    &mut continue_context,
                    loop_parent_context,
                    artifacts,
                    is_do,
                    !pre_conditions_applied,
                    condition_offset + 1 == pre_conditions.len(),
                )?;
            }

            pre_conditions_applied = true;
        }

        loop_scope = unsafe {
            // SAFETY: we know the loop scope will remain in the context.
            artifacts.take_loop_scope_unchecked()
        };

        update_loop_scope_contexts(
            &loop_scope,
            loop_context,
            &mut continue_context,
            loop_parent_context,
            context,
            body_end_is_reached,
        );

        if !continue_context.flags.has_returned() {
            let mut post_context = continue_context.clone();
            post_context.flags.set_inside_loop_expressions(true);
            for post_expression in &post_expressions {
                post_expression.analyze(context, &mut post_context, artifacts)?;
            }
        }
    } else {
        let original_parent_context = loop_parent_context.clone();

        let mut pre_loop_context = loop_context.clone();

        let (result, mut recorded_issues) = context.record(|context| {
            if !is_do {
                artifacts.set_loop_scope(loop_scope);
                for (condition_offset, pre_condition) in pre_conditions.iter().enumerate() {
                    apply_pre_condition_to_loop_context(
                        context,
                        pre_condition,
                        unsafe {
                            // SAFETY: we know the pre_condition_clauses will contain
                            // the clauses for the pre_condition at condition_offset.
                            pre_condition_clauses.get_unchecked_mut(condition_offset)
                        },
                        loop_context,
                        loop_parent_context,
                        artifacts,
                        is_do,
                        !pre_conditions_applied,
                        condition_offset + 1 == pre_conditions.len(),
                    )?;
                }

                pre_conditions_applied = true;

                // SAFETY: `artifacts.loop_scope` was set above before analyzing pre-conditions; taking it
                // back into the local `loop_scope` binding is sound because no other code path consumes it.
                loop_scope = unsafe { artifacts.take_loop_scope_unchecked() };
            }

            let mut continue_context = loop_context.clone();

            loop_scope = {
                artifacts.set_loop_scope(loop_scope);
                analyze_statements(statements, context, &mut continue_context, artifacts)?;

                unsafe {
                    // SAFETY: we know the loop scope will remain in the context.
                    artifacts.take_loop_scope_unchecked()
                }
            };

            update_loop_scope_contexts(
                &loop_scope,
                loop_context,
                &mut continue_context,
                &original_parent_context,
                context,
                body_end_is_reached,
            );

            if is_do {
                inner_do_context = Some(continue_context.clone());

                artifacts.set_loop_scope(loop_scope);
                for (condition_offset, pre_condition) in pre_conditions.iter().enumerate() {
                    always_assigned_before_loop_body_variables.extend(apply_pre_condition_to_loop_context(
                        context,
                        pre_condition,
                        unsafe {
                            // SAFETY: we know the pre_condition_clauses will contain
                            // the clauses for the pre_condition at condition_offset.
                            pre_condition_clauses.get_unchecked_mut(condition_offset)
                        },
                        &mut continue_context,
                        loop_parent_context,
                        artifacts,
                        is_do,
                        !pre_conditions_applied,
                        condition_offset + 1 == pre_conditions.len(),
                    )?);
                }

                pre_conditions_applied = true;

                // SAFETY: `artifacts.loop_scope` was set above before analyzing the condition.
                loop_scope = unsafe { artifacts.take_loop_scope_unchecked() };
            }

            continue_context.flags.set_inside_loop_expressions(true);
            for post_expression in &post_expressions {
                post_expression.analyze(context, &mut continue_context, artifacts)?;
            }

            continue_context.flags.set_inside_loop_expressions(false);

            Result::<_, AnalysisError>::Ok((loop_scope, continue_context))
        });

        (loop_scope, continue_context) = result?;

        let first_iteration_issues = if is_do { recorded_issues.clone() } else { IssueCollection::new() };

        if !pre_conditions.is_empty() && loop_scope.truthy_pre_conditions {
            always_enters_loop.set(true);
        }

        for (variable_id, continue_type) in continue_context.locals.iter_mut() {
            let Some(parent_type) = original_parent_context.locals.get(variable_id) else {
                continue;
            };

            if !parent_type.is_single() {
                continue;
            }

            let TAtomic::Scalar(TScalar::Integer(parent_int)) = parent_type.get_single() else {
                continue;
            };

            let mut body_bounds: Option<(Option<i64>, Option<i64>)> = None;
            let mut all_integers = true;
            for atomic in continue_type.types.iter() {
                let TAtomic::Scalar(TScalar::Integer(int)) = atomic else {
                    all_integers = false;
                    break;
                };
                let (lb, ub) = int.get_bounds();
                body_bounds = Some(match body_bounds {
                    None => (lb, ub),
                    Some((prev_lb, prev_ub)) => (
                        match (prev_lb, lb) {
                            (Some(a), Some(b)) => Some(std::cmp::min(a, b)),
                            _ => None,
                        },
                        match (prev_ub, ub) {
                            (Some(a), Some(b)) => Some(std::cmp::max(a, b)),
                            _ => None,
                        },
                    ),
                });
            }
            if !all_integers {
                continue;
            }
            let Some((body_lb, body_ub)) = body_bounds else {
                continue;
            };

            let (parent_lb, parent_ub) = parent_int.get_bounds();

            let ub_grew = match (parent_ub, body_ub) {
                (Some(p), Some(b)) => b > p,
                (Some(_), None) => true,
                _ => false,
            };
            let lb_shrunk = match (parent_lb, body_lb) {
                (Some(p), Some(b)) => b < p,
                (Some(_), None) => true,
                _ => false,
            };

            let new_ub = if ub_grew { None } else { body_ub };
            let new_lb = if lb_shrunk { None } else { body_lb };

            if new_ub != body_ub || new_lb != body_lb {
                *continue_type = Rc::new(TUnion::from_atomic(TAtomic::Scalar(TScalar::Integer(
                    TInteger::from_bounds(new_lb, new_ub),
                ))));
            }
        }

        let mut i = 0;
        let supports_convergence = convergence::supports_context(
            context,
            &continue_context,
            loop_parent_context,
            &pre_loop_context,
            artifacts,
        ) && convergence::supports_nodes(statements, pre_conditions, &post_expressions);
        let mut previous_input: Option<Box<convergence::Snapshot<'ctx>>> = None;
        let mut converged_passes = 0;
        let cleaned_range = statements
            .first()
            .zip(statements.last())
            .map(|(first, last)| (first.span().start.offset, last.span().end.offset));
        let condition_variables: WordSet = {
            let mut variables = ShortCircuitedVariables::default();
            for pre_condition in pre_conditions {
                variables.walk_expression(pre_condition, &mut ());
            }

            variables.always.into_iter().chain(variables.sometimes).collect()
        };
        let (unseeded_variables, nested_loop_variables) =
            get_unseeded_variables(statements, pre_conditions, &post_expressions);
        let mut previous_pass_types: WordMap<Rc<TUnion>> = WordMap::default();
        while i <= assignment_depth {
            let previous_output = previous_input
                .as_ref()
                .filter(|previous| previous.outputs_match(artifacts, recorded_issues.is_empty()))
                .map(|_| Box::new(continue_context.clone()));
            let mut variables_to_remove = Vec::new();

            loop_scope.iteration_count += 1;
            #[cfg(test)]
            convergence::record_body_pass();

            let forgotten_variable_ids: Vec<Word> = pre_loop_context
                .locals
                .keys()
                .filter(|variable_id| !continue_context.locals.contains_key(*variable_id))
                .copied()
                .collect();
            let mut has_changes = !forgotten_variable_ids.is_empty();

            // A call in the body may have changed what it made the analysis forget, such as a property.
            for variable_id in forgotten_variable_ids {
                pre_loop_context.remove_variable_from_conflicting_clauses(context, variable_id, None);
            }

            let mut different_from_pre_loop_types = HashSet::default();

            for (variable_id, continue_context_type) in continue_context.locals.clone() {
                let has_self_descending_reference = continue_context
                    .references_in_scope
                    .get(&variable_id)
                    .is_some_and(|referenced| *referenced != variable_id && var_has_root(*referenced, variable_id));

                if always_assigned_before_loop_body_variables.contains(&variable_id) {
                    // set the variables to whatever the while/foreach loop expects them to be
                    if let Some(pre_loop_context_type) = pre_loop_context.locals.get(&variable_id) {
                        if continue_context_type != *pre_loop_context_type {
                            different_from_pre_loop_types.insert(variable_id);
                            has_changes = true;
                        }
                    } else {
                        has_changes = true;
                    }
                } else if let Some(parent_context_type) = original_parent_context.locals.get(&variable_id) {
                    if continue_context_type != *parent_context_type {
                        if !has_self_descending_reference {
                            has_changes = true;
                        }

                        continue_context.locals.insert(
                            variable_id,
                            Rc::new(simplify_generic_subset_arrays(combine_loop_types(
                                &continue_context_type,
                                parent_context_type,
                                context.codebase,
                                CombinerOptions {
                                    fold_empty_array: always_enters_loop.get(),
                                    ..CombinerOptions::default()
                                },
                                has_self_descending_reference,
                            ))),
                        );

                        pre_loop_context.remove_variable_from_conflicting_clauses(context, variable_id, None);

                        loop_parent_context.possibly_assigned_variable_ids.insert(variable_id);
                    }

                    if let Some(loop_context_type) = loop_context.locals.get(&variable_id)
                        && continue_context_type != *loop_context_type
                    {
                        if !has_self_descending_reference {
                            has_changes = true;
                        }

                        let combined = combine_loop_types(
                            &continue_context_type,
                            loop_context_type,
                            codebase,
                            CombinerOptions {
                                fold_empty_array: always_enters_loop.get(),
                                ..CombinerOptions::default()
                            },
                            has_self_descending_reference,
                        );

                        let combined = simplify_generic_subset_arrays(combined);

                        continue_context.locals.insert(variable_id, Rc::new(combined));

                        // if there's a change, invalidate related clauses
                        pre_loop_context.remove_variable_from_conflicting_clauses(context, variable_id, None);
                    }

                    if let Some(current_type) = continue_context.locals.get(&variable_id).cloned() {
                        let current_type = match previous_pass_types.get(&variable_id) {
                            Some(previous_type) if !Rc::ptr_eq(previous_type, &current_type) => {
                                match widen_growing_integers(context.codebase, &current_type, previous_type) {
                                    Some(widened) => {
                                        let widened = Rc::new(widened);
                                        continue_context.locals.insert(variable_id, Rc::clone(&widened));
                                        widened
                                    }
                                    None => current_type,
                                }
                            }
                            _ => current_type,
                        };

                        previous_pass_types.insert(variable_id, current_type);
                    }
                } else {
                    if !recorded_issues.is_empty() && (is_do || !nested_loop_variables.contains(&variable_id)) {
                        has_changes = true;
                    }

                    if !unseeded_variables.contains(&variable_id)
                        && (is_do || !condition_variables.contains(&variable_id))
                        && !variable_id.is_access_path()
                        && !continue_context.references_in_scope.contains_key(&variable_id)
                    {
                        let previous_type = previous_pass_types
                            .get(&variable_id)
                            .or_else(|| loop_scope.seeded_loop_variables.get(&variable_id))
                            .cloned();
                        let mut current_type = continue_context_type;
                        if let Some(previous_type) = &previous_type {
                            if is_do && previous_type.types != current_type.types {
                                current_type = Rc::new(combine_union_types(
                                    previous_type,
                                    &current_type,
                                    codebase,
                                    CombinerOptions::default(),
                                ));
                            }

                            if let Some(widened) =
                                widen_growing_integers(context.codebase, &current_type, previous_type)
                            {
                                current_type = Rc::new(widened);
                            }

                            continue_context.locals.insert(variable_id, Rc::clone(&current_type));
                        }

                        if previous_type.is_none_or(|previous_type| previous_type.types != current_type.types) {
                            has_changes = true;
                        }

                        previous_pass_types.insert(variable_id, current_type);
                    }

                    if !is_do || variable_id.is_access_path() {
                        variables_to_remove.push(variable_id);
                    }
                }
            }

            for (variable_id, parent_context_type) in &original_parent_context.locals {
                if continue_context.locals.contains_key(variable_id)
                    || !continue_context.possibly_assigned_variable_ids.contains(variable_id)
                    || variable_id.as_bytes().contains(&b'[')
                    || variable_id.as_bytes().contains(&b'-')
                    || variable_id.as_bytes().contains(&b':')
                {
                    continue;
                }

                let mut possibly_unset_type = (**parent_context_type).clone();
                possibly_unset_type.set_possibly_undefined(true, None);
                continue_context.locals.insert(*variable_id, Rc::new(possibly_unset_type));
                continue_context.possibly_undefined_variable_ids.insert(*variable_id);
            }

            continue_context.flags.set_has_returned(false);

            // if there are no changes to the types, no need to re-examine
            if !has_changes {
                if previous_input.take().is_some() {
                    artifacts.finish_expression_type_checkpoint(CheckpointAction::Keep);
                }
                continue_context.flags.set_inside_loop_expressions(true);
                let (result, _) = context.record(|context| {
                    for post_expression in &post_expressions {
                        post_expression.analyze(context, &mut continue_context, artifacts)?;
                    }

                    Ok::<(), AnalysisError>(())
                });
                result?;
                continue_context.flags.set_inside_loop_expressions(false);

                break;
            }

            loop_scope.seeded_loop_variables.clear();
            for variable_id in variables_to_remove {
                let is_plain_variable = !variable_id.is_access_path();
                if is_plain_variable
                    && !condition_variables.contains(&variable_id)
                    && !unseeded_variables.contains(&variable_id)
                    && !continue_context.references_in_scope.contains_key(&variable_id)
                {
                    let end_type = continue_context.locals.get(&variable_id).cloned();
                    let continue_type = loop_scope.possibly_defined_loop_variables.get(&variable_id).cloned();
                    let seeded_type = match (end_type, continue_type) {
                        (Some(end_type), Some(continue_type)) => {
                            Some(combine_union_types(&end_type, &continue_type, codebase, CombinerOptions::default()))
                        }
                        (Some(only_type), None) | (None, Some(only_type)) => Some((*only_type).clone()),
                        (None, None) => None,
                    };

                    if let Some(mut seeded_type) = seeded_type {
                        seeded_type.set_possibly_undefined(true, None);
                        seeded_type.set_populated(false);
                        let seeded_type = Rc::new(seeded_type);
                        loop_scope.seeded_loop_variables.insert(variable_id, Rc::clone(&seeded_type));
                        continue_context.locals.insert(variable_id, seeded_type);
                        continue_context.possibly_undefined_variable_ids.insert(variable_id);
                        continue_context.variables_possibly_in_scope.insert(variable_id);

                        continue;
                    }
                }

                if unseeded_variables.contains(&variable_id) {
                    continue_context.variables_possibly_in_scope.remove(&variable_id);
                    continue_context.possibly_undefined_variable_ids.remove(&variable_id);
                }

                continue_context.locals.remove(&variable_id);
            }

            continue_context.clauses.clone_from(&pre_loop_context.clauses);
            continue_context
                .parent_conflicting_clause_variables
                .clone_from(&pre_loop_context.parent_conflicting_clause_variables);
            continue_context
                .possibly_assigned_variable_ids
                .clone_from(&pre_loop_context.possibly_assigned_variable_ids);
            continue_context.by_reference_constraints.clone_from(&pre_loop_context.by_reference_constraints);

            // Only compare later passes: the first body visit records extra break-path state.
            // An unchanged normalized input repeats the last complete output and recorded issues.
            if let Some(previous_output) = previous_output
                && previous_input.as_ref().is_some_and(|previous| {
                    previous.matches(
                        context,
                        &continue_context,
                        loop_context,
                        loop_parent_context,
                        &pre_loop_context,
                        &loop_scope,
                        artifacts,
                        recorded_issues.is_empty(),
                        cleaned_range,
                    )
                })
            {
                artifacts.finish_expression_type_checkpoint(CheckpointAction::Keep);
                previous_input = None;
                continue_context = *previous_output;
                converged_passes = assignment_depth - i + 1;
                #[cfg(test)]
                convergence::record_skipped_passes(converged_passes);
                loop_scope.iteration_count += converged_passes - 1;
                break;
            }

            if previous_input.take().is_some() {
                artifacts.finish_expression_type_checkpoint(CheckpointAction::Keep);
            }
            previous_input = (supports_convergence && i < assignment_depth)
                .then(|| {
                    convergence::Snapshot::capture(
                        context,
                        &continue_context,
                        loop_context,
                        loop_parent_context,
                        &pre_loop_context,
                        &loop_scope,
                        artifacts,
                        recorded_issues.is_empty(),
                    )
                })
                .flatten();
            if previous_input.is_some() {
                artifacts.begin_expression_type_checkpoint();
            }

            let (result, new_recorded_issues) = context.record(|context| -> Result<LoopScope, AnalysisError> {
                for (condition_offset, pre_condition) in pre_conditions.iter().enumerate() {
                    if is_do {
                        context.collector.start_recording();
                    }

                    let result = apply_pre_condition_to_loop_context(
                        context,
                        pre_condition,
                        unsafe {
                            // SAFETY: we know the pre_condition_clauses will contain
                            // the clauses for the pre_condition at condition_offset.
                            pre_condition_clauses.get_unchecked_mut(condition_offset)
                        },
                        &mut continue_context,
                        loop_parent_context,
                        artifacts,
                        is_do,
                        !pre_conditions_applied,
                        condition_offset + 1 == pre_conditions.len(),
                    );

                    if is_do {
                        context.collector.finish_recording();
                    }

                    result?;
                }

                if is_do {
                    for (variable_id, parent_type) in &original_parent_context.locals {
                        if let Some(continue_type) = continue_context.locals.get_mut(variable_id) {
                            *continue_type = combine_union_types_rc(
                                continue_type,
                                parent_type,
                                codebase,
                                CombinerOptions::default(),
                            );
                        }
                    }

                    continue_context.locals.retain(|variable_id, _| {
                        original_parent_context.locals.contains_key(variable_id) || !variable_id.is_access_path()
                    });
                }

                pre_conditions_applied = true;

                for variable_id in &always_assigned_before_loop_body_variables {
                    let pre_loop_context_type = pre_loop_context.locals.get(variable_id);

                    if if different_from_pre_loop_types.contains(variable_id) {
                        true
                    } else if continue_context.locals.contains_key(variable_id) {
                        pre_loop_context_type.is_none()
                    } else {
                        true
                    } {
                        if let Some(pre_loop_context_type) = pre_loop_context_type {
                            continue_context.locals.insert(*variable_id, Rc::clone(pre_loop_context_type));
                        } else {
                            continue_context.locals.remove(variable_id);
                        }
                    }
                }

                continue_context.clauses.clone_from(&pre_loop_context.clauses);

                clean_nodes(statements, artifacts);

                let loop_scope = {
                    artifacts.set_loop_scope(loop_scope);
                    analyze_statements(statements, context, &mut continue_context, artifacts)?;

                    unsafe {
                        // SAFETY: we know the loop scope will remain in the context.
                        artifacts.take_loop_scope_unchecked()
                    }
                };

                update_loop_scope_contexts(
                    &loop_scope,
                    loop_context,
                    &mut continue_context,
                    &original_parent_context,
                    context,
                    body_end_is_reached,
                );

                if is_do {
                    inner_do_context = Some(continue_context.clone());

                    for (condition_offset, pre_condition) in pre_conditions.iter().enumerate() {
                        apply_pre_condition_to_loop_context(
                            context,
                            pre_condition,
                            unsafe {
                                // SAFETY: we know the pre_condition_clauses will contain
                                // the clauses for the pre_condition at condition_offset.
                                pre_condition_clauses.get_unchecked_mut(condition_offset)
                            },
                            &mut continue_context,
                            loop_parent_context,
                            artifacts,
                            is_do,
                            !pre_conditions_applied,
                            condition_offset + 1 == pre_conditions.len(),
                        )?;
                    }

                    pre_conditions_applied = true;
                }

                continue_context.flags.set_inside_loop_expressions(true);
                for post_expression in &post_expressions {
                    clean_expression(post_expression, artifacts);
                    post_expression.analyze(context, &mut continue_context, artifacts)?;
                }
                continue_context.flags.set_inside_loop_expressions(false);

                Ok(loop_scope)
            });

            if result.is_err() && previous_input.take().is_some() {
                artifacts.finish_expression_type_checkpoint(CheckpointAction::Keep);
            }
            loop_scope = result?;
            recorded_issues = new_recorded_issues;

            i += 1;
        }

        if previous_input.is_some() {
            artifacts.finish_expression_type_checkpoint(CheckpointAction::Keep);
        }
        tracing::trace!(file = %String::from_utf8_lossy(context.source_file.name.as_ref()), offset = loop_scope.span.start.offset, converged_passes, "Loop convergence skips");

        for issue in &first_iteration_issues {
            if !is_iteration_dependent_truthiness_issue(issue.code.as_deref())
                && !recorded_issues.iter().any(|existing| existing == issue)
            {
                recorded_issues.push(issue.clone());
            }
        }

        for issue in recorded_issues {
            if is_do
                && is_iteration_dependent_truthiness_issue(issue.code.as_deref())
                && !first_iteration_issues.iter().any(|first| {
                    first.code == issue.code
                        && first.annotations.first().map(|annotation| annotation.span)
                            == issue.annotations.first().map(|annotation| annotation.span)
                })
            {
                continue;
            }

            context.collector.report(issue);
        }
    }

    debug_assert!(pre_conditions_applied, "Pre-conditions should have been applied at least once.");

    let does_sometimes_break = loop_scope.final_actions.contains(ControlAction::Break);
    let does_sometimes_continue = loop_scope.final_actions.contains(ControlAction::Continue);
    let does_always_break = does_sometimes_break && loop_scope.final_actions.len() == 1;
    let preserve_array_shapes_for = continue_context
        .references_in_scope
        .iter()
        .filter_map(|(reference, referenced)| {
            (*reference != *referenced && var_has_root(*referenced, *reference)).then_some(*reference)
        })
        .collect::<WordSet>();

    let can_overwrite_empty_array = always_enters_loop.get() && !does_sometimes_break && !does_sometimes_continue;
    if does_sometimes_break {
        if inner_do_context.is_some() {
            // The `do`-`while` caller adds the break types once it has applied the negated condition
            // to the end of the body, which the breaks never reach.
            for variable_id in loop_scope.possibly_redefined_loop_parent_variables.keys() {
                loop_parent_context.possibly_assigned_variable_ids.insert(*variable_id);
            }
        } else {
            for (variable_id, variable_type) in &loop_scope.possibly_redefined_loop_parent_variables {
                if let Some(loop_parent_context_type) = loop_parent_context.locals.get_mut(variable_id) {
                    *loop_parent_context_type = Rc::new(combine_loop_types(
                        variable_type,
                        loop_parent_context_type,
                        codebase,
                        CombinerOptions {
                            overwrite_empty_array: can_overwrite_empty_array,
                            ..CombinerOptions::default()
                        },
                        preserve_array_shapes_for.contains(variable_id),
                    ));
                }

                loop_parent_context.possibly_assigned_variable_ids.insert(*variable_id);
            }
        }
    }

    for (variable_id, variable_type) in &loop_parent_context.locals.clone() {
        if let Some(loop_context_type) = loop_context.locals.get(variable_id) {
            if loop_context_type != variable_type {
                loop_parent_context.locals.insert(
                    *variable_id,
                    Rc::new(combine_loop_types(
                        variable_type,
                        loop_context_type,
                        codebase,
                        CombinerOptions {
                            overwrite_empty_array: can_overwrite_empty_array,
                            ..CombinerOptions::default()
                        },
                        preserve_array_shapes_for.contains(variable_id),
                    )),
                );

                loop_parent_context.remove_variable_from_conflicting_clauses(context, *variable_id, None);
            } else if let Some(loop_parent_context_type) = loop_parent_context.locals.get_mut(variable_id)
                && loop_parent_context_type != loop_context_type
            {
                *loop_parent_context_type = Rc::clone(loop_context_type);
            }
        }
    }

    for variable_id in loop_context.assigned_variable_ids.keys() {
        if loop_parent_context.locals.contains_key(variable_id) {
            loop_parent_context.remove_variable_from_conflicting_clauses(context, *variable_id, None);
        }
    }

    if !does_always_break {
        let footprint = memo::get_loop_footprint(artifacts, loop_scope.span);
        for (variable_id, variable_type) in loop_parent_context.locals.clone() {
            if let Some(continue_context_type) = continue_context.locals.get_mut(&variable_id) {
                if continue_context_type.is_mixed() {
                    let exit_type = if variable_type.has_mixed()
                        || !continue_context_type
                            .types
                            .iter()
                            .all(|atomic| matches!(atomic, TAtomic::Mixed(mixed) if mixed.is_vanilla()))
                    {
                        Rc::new(combine_union_types(
                            &variable_type,
                            continue_context_type,
                            codebase,
                            CombinerOptions::default(),
                        ))
                    } else {
                        Rc::clone(continue_context_type)
                    };

                    loop_parent_context.locals.insert(variable_id, exit_type);
                    if !footprint
                        .as_ref()
                        .is_some_and(|footprint| memo::is_untouched(variable_id, footprint, loop_parent_context))
                    {
                        loop_parent_context.remove_variable_from_conflicting_clauses(context, variable_id, None);
                    }
                } else if continue_context_type != &variable_type {
                    loop_parent_context.locals.insert(
                        variable_id,
                        Rc::new(combine_loop_types(
                            &variable_type,
                            continue_context_type,
                            codebase,
                            CombinerOptions {
                                overwrite_empty_array: can_overwrite_empty_array,
                                ..CombinerOptions::default()
                            },
                            preserve_array_shapes_for.contains(&variable_id),
                        )),
                    );
                    loop_parent_context.remove_variable_from_conflicting_clauses(context, variable_id, None);
                } else if let Some(loop_parent_context_type) = loop_parent_context.locals.get_mut(&variable_id) {
                    *loop_parent_context_type = Rc::clone(continue_context_type);
                }
            } else if continue_context.possibly_assigned_variable_ids.contains(&variable_id)
                && !variable_id.as_bytes().contains(&b'[')
                && !variable_id.as_bytes().contains(&b'-')
                && !variable_id.as_bytes().contains(&b':')
            {
                let mut possibly_unset_type = Rc::unwrap_or_clone(variable_type);
                possibly_unset_type.set_possibly_undefined(true, None);
                loop_parent_context.locals.insert(variable_id, Rc::new(possibly_unset_type));
                loop_parent_context.possibly_undefined_variable_ids.insert(variable_id);
            } else {
                loop_parent_context.locals.remove(&variable_id);
            }
        }
    }

    if !pre_conditions.is_empty() && !pre_condition_clauses.is_empty() {
        let only_condition_variables = does_sometimes_break.then_some(&loop_scope.variables_defined_by_condition);
        let pre_condition_clauses: Vec<Clause> = pre_condition_clauses.into_iter().flatten().collect();
        let tested_condition = pre_conditions[pre_conditions.len() - 1];
        let negated_pre_condition_clauses = negate_or_synthesize(
            &pre_condition_clauses,
            tested_condition,
            context.get_assertion_context_from_block(&continue_context),
            artifacts,
            &context.settings.algebra_thresholds(),
            context.settings.formula_size_threshold,
        );

        let mut assignments = vec![];
        for pre_condition in pre_conditions {
            collect_condition_assignments(pre_condition, &mut assignments);
        }

        for (variable, value) in assignments {
            let variable_id = word(variable.name);
            let Some(value_type) = artifacts.get_rc_expression_type(value) else {
                continue;
            };

            if only_condition_variables.is_none_or(|variable_ids| variable_ids.contains(&variable_id)) {
                if let Some(inner_do_context) = inner_do_context.as_mut() {
                    inner_do_context.locals.insert(variable_id, Rc::clone(value_type));
                }

                continue_context.locals.insert(variable_id, Rc::clone(value_type));
            } else if let Some(end_type) = continue_context.locals.get(&variable_id) {
                let combined = combine_union_types(end_type, value_type, codebase, CombinerOptions::default());
                continue_context.locals.insert(variable_id, Rc::new(combined));
            }
        }

        let (mut negated_pre_condition_types, _) =
            find_satisfying_assignments(negated_pre_condition_clauses.iter().as_slice(), None, &mut WordSet::default());
        if let Some(variable_ids) = only_condition_variables {
            negated_pre_condition_types.retain(|variable_id, _| variable_ids.contains(variable_id));
        }

        if !negated_pre_condition_types.is_empty() {
            let mut changed_variable_ids = WordSet::default();

            if is_do {
                for variable_id in negated_pre_condition_types.keys() {
                    if let Some(pre_loop_type) = loop_parent_context.locals.get(variable_id)
                        && let Some(end_type) = continue_context.locals.get(variable_id)
                        && end_type != pre_loop_type
                    {
                        let combined =
                            combine_union_types(pre_loop_type, end_type, codebase, CombinerOptions::default());
                        continue_context.locals.insert(*variable_id, Rc::new(combined));
                    }
                }
            }

            reconcile_keyed_types(
                context,
                &negated_pre_condition_types,
                AssertionMap::default(),
                &mut continue_context,
                &mut changed_variable_ids,
                &WordSet::default(),
                &unsafe {
                    // SAFETY: we know that pre_conditions is not empty, so we can safely
                    // get the span of the first pre_condition.
                    pre_conditions.get_unchecked(0).span()
                },
                true,
                false,
            );

            if does_sometimes_break {
                changed_variable_ids.clear();
            }

            let mut parent_assertions = AssertionMap::default();
            for (variable_id, assertions) in &negated_pre_condition_types {
                if !changed_variable_ids.contains(variable_id)
                    && let Some(parent_type) = loop_parent_context.locals.get(variable_id)
                    && continue_context.locals.get(variable_id).is_some_and(|end_type| end_type != parent_type)
                {
                    parent_assertions.insert(*variable_id, assertions.clone());
                }
            }

            let mut condition_variables = ShortCircuitedVariables::default();
            if !always_enters_loop.get() {
                for pre_condition in pre_conditions {
                    condition_variables.walk_expression(pre_condition, &mut ());
                }
            }

            for variable_id in changed_variable_ids {
                if !always_enters_loop.get()
                    && !condition_variables.assigned.contains(&variable_id)
                    && loop_parent_context.locals.contains_key(&variable_id)
                    && let Some(assertions) = negated_pre_condition_types.get(&variable_id)
                {
                    parent_assertions.insert(variable_id, assertions.clone());
                    continue;
                }

                if let Some(reconciled_type) = continue_context.locals.get(&variable_id) {
                    if loop_parent_context.locals.contains_key(&variable_id)
                        || (!reconciled_type.possibly_undefined() && !variable_id.is_access_path())
                    {
                        loop_parent_context.locals.insert(variable_id, Rc::clone(reconciled_type));
                    }

                    loop_parent_context.remove_variable_from_conflicting_clauses(context, variable_id, None);
                }
            }

            if !parent_assertions.is_empty() {
                let mut changed_parent_variable_ids = WordSet::default();

                reconcile_keyed_types(
                    context,
                    &parent_assertions,
                    AssertionMap::default(),
                    loop_parent_context,
                    &mut changed_parent_variable_ids,
                    &WordSet::default(),
                    &unsafe {
                        // SAFETY: we know that pre_conditions is not empty.
                        pre_conditions.get_unchecked(0).span()
                    },
                    false,
                    false,
                );

                for variable_id in changed_parent_variable_ids {
                    loop_parent_context.remove_variable_from_conflicting_clauses(context, variable_id, None);
                }
            }
        }
    }

    if always_enters_loop.get() && does_sometimes_continue {
        for (variable_id, variable_type) in &loop_scope.possibly_defined_loop_variables {
            if loop_parent_context.locals.contains_key(variable_id) || continue_context.locals.contains_key(variable_id)
            {
                continue;
            }

            let mut variable_type = (**variable_type).clone();
            variable_type.set_possibly_undefined(true, None);
            loop_parent_context.locals.insert(*variable_id, Rc::new(variable_type));
            loop_parent_context.possibly_undefined_variable_ids.insert(*variable_id);
            loop_parent_context.variables_possibly_in_scope.insert(*variable_id);
        }
    }

    let mut header_variables = ShortCircuitedVariables::default();
    if always_enters_loop.get() && does_sometimes_continue && !does_sometimes_break {
        for expression in pre_conditions.iter().chain(&post_expressions) {
            header_variables.walk_expression(expression, &mut ());
        }
    }

    if always_enters_loop.get() {
        for (variable_id, variable_type) in &continue_context.locals {
            // if there are break statements in the loop it's not certain
            // that the loop has finished executing, so the assertions at the end
            // the loop in the while conditional may not hold
            if does_sometimes_break || does_sometimes_continue {
                if does_sometimes_break
                    && !loop_scope.parent_context_variables.contains_key(variable_id)
                    && !loop_scope
                        .variables_defined_at_every_break
                        .as_ref()
                        .is_some_and(|defined_at_every_break| defined_at_every_break.contains(variable_id))
                {
                    let mut variable_type = match loop_scope.possibly_defined_loop_parent_variables.get(variable_id) {
                        Some(possibly_defined_type) => combine_loop_types(
                            variable_type,
                            possibly_defined_type,
                            codebase,
                            CombinerOptions::default(),
                            preserve_array_shapes_for.contains(variable_id),
                        ),
                        None => (**variable_type).clone(),
                    };

                    variable_type.set_possibly_undefined(true, None);
                    loop_parent_context.locals.insert(*variable_id, Rc::new(variable_type));
                    loop_parent_context.possibly_undefined_variable_ids.insert(*variable_id);
                    loop_parent_context.variables_possibly_in_scope.insert(*variable_id);
                    continue;
                }

                if let Some(possibly_defined_type) = loop_scope.possibly_defined_loop_parent_variables.get(variable_id)
                {
                    loop_parent_context.locals.insert(
                        *variable_id,
                        Rc::new(combine_loop_types(
                            variable_type,
                            possibly_defined_type,
                            codebase,
                            CombinerOptions {
                                overwrite_empty_array: can_overwrite_empty_array,
                                ..CombinerOptions::default()
                            },
                            preserve_array_shapes_for.contains(variable_id),
                        )),
                    );
                } else if let Some(possibly_redefined_type) =
                    loop_scope.possibly_redefined_loop_parent_variables.get(variable_id)
                {
                    loop_parent_context.locals.insert(
                        *variable_id,
                        Rc::new(combine_loop_types(
                            variable_type,
                            possibly_redefined_type,
                            codebase,
                            CombinerOptions {
                                overwrite_empty_array: can_overwrite_empty_array,
                                ..CombinerOptions::default()
                            },
                            preserve_array_shapes_for.contains(variable_id),
                        )),
                    );
                } else if !does_sometimes_break
                    && !header_variables.mentions(*variable_id)
                    && let Some(continue_type) = loop_scope.parent_variables_at_continues.get(variable_id)
                {
                    loop_parent_context.locals.insert(
                        *variable_id,
                        Rc::new(combine_loop_types(
                            variable_type,
                            continue_type,
                            codebase,
                            CombinerOptions::default(),
                            preserve_array_shapes_for.contains(variable_id),
                        )),
                    );
                }
            } else {
                loop_parent_context.locals.insert(*variable_id, Rc::clone(variable_type));

                if continue_context.possibly_undefined_variable_ids.contains(variable_id) {
                    loop_parent_context.possibly_undefined_variable_ids.insert(*variable_id);
                }
            }
        }
    }

    if let Some(inner_do_context) = inner_do_context {
        continue_context = inner_do_context;
    }

    // Track references set in the loop to make sure they aren't reused later
    let rebound_references: Vec<Word> = if always_enters_loop.get() && !does_sometimes_break && !does_sometimes_continue
    {
        loop_parent_context
            .references_in_scope
            .iter()
            .filter(|(reference, target)| continue_context.references_in_scope.get(*reference) != Some(*target))
            .map(|(reference, _)| *reference)
            .collect()
    } else {
        Vec::new()
    };
    loop_parent_context.mark_references_possibly_from_confusing_scope(continue_context.get_reference_ids());
    for reference in rebound_references {
        loop_parent_context.detach_reference(reference);
    }
    loop_parent_context.merge_references(&continue_context);

    // Checked again now that the body's calls to `never` functions are known.
    loop_scope.body_end_is_reached = body_end_is_reached
        && (loop_scope.variables_defined_at_every_continue.is_none()
            || ControlAction::from_statements(statements.iter().collect(), vec![], Some(artifacts), true)
                .contains(ControlAction::None));

    Ok((continue_context, loop_scope))
}

/// Marks the optional keys a loop that always enters added to an array as definite.
///
/// The loop writes them on its first pass. Keys the array already had before the loop
/// keep their optionality, at every nesting level.
fn mark_new_array_keys_definite(union: &mut TUnion, previous: Option<&TUnion>) -> bool {
    let previous_atomics = previous.map_or(&[][..], |previous| previous.types.as_ref());
    let mut changed = false;
    for atomic in union.types.to_mut().iter_mut() {
        match atomic {
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items, parameters, .. })) => {
                if let Some(items) = known_items {
                    for (key, (optional, value)) in Arc::make_mut(items).iter_mut() {
                        let previous_item = previous_atomics.iter().find_map(|previous| match previous {
                            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: Some(items), .. })) => {
                                items.get(key)
                            }
                            _ => None,
                        });

                        if *optional && previous_item.is_none() {
                            *optional = false;
                            changed = true;
                        }

                        changed |= mark_new_array_keys_definite(value, previous_item.map(|(_, value)| value));
                    }
                }

                if let Some((_, value_type)) = parameters {
                    let previous_value = previous_atomics.iter().find_map(|previous| match previous {
                        TAtomic::Array(TArray::Keyed(TKeyedArray { parameters: Some((_, value)), .. })) => {
                            Some(&**value)
                        }
                        _ => None,
                    });

                    changed |= mark_new_array_keys_definite(Arc::make_mut(value_type), previous_value);
                }
            }
            TAtomic::Array(TArray::List(TList { known_elements, element_type, .. })) => {
                if let Some(elements) = known_elements {
                    for (index, (optional, value)) in Arc::make_mut(elements).iter_mut() {
                        let previous_element = previous_atomics.iter().find_map(|previous| match previous {
                            TAtomic::Array(TArray::List(TList { known_elements: Some(elements), .. })) => {
                                elements.get(index)
                            }
                            _ => None,
                        });

                        if *optional && previous_element.is_none() {
                            *optional = false;
                            changed = true;
                        }

                        changed |= mark_new_array_keys_definite(value, previous_element.map(|(_, value)| value));
                    }
                }

                let previous_element_type = previous_atomics.iter().find_map(|previous| match previous {
                    TAtomic::Array(TArray::List(TList { element_type, .. })) => Some(&**element_type),
                    _ => None,
                });

                changed |= mark_new_array_keys_definite(Arc::make_mut(element_type), previous_element_type);
            }
            _ => {}
        }
    }

    changed
}

/// Returns whether an issue's claim can be invalidated by a later do-while iteration.
///
/// The first iteration is analyzed with the pre-loop types, then the body is analyzed
/// again with the stabilized loop-carried types. Safety issues found only on the first
/// iteration remain relevant because a do-while body always executes once. A claim that
/// a condition or comparison is always true or false, however, is only valid when it is
/// also found after the loop types stabilize.
fn is_iteration_dependent_truthiness_issue(code: Option<&str>) -> bool {
    let Some(code) = code else {
        return false;
    };

    matches!(
        IssueCode::from_str(code),
        Ok(IssueCode::ImpossibleCondition
            | IssueCode::RedundantComparison
            | IssueCode::RedundantCondition
            | IssueCode::RedundantTypeComparison
            | IssueCode::ImpossibleTypeComparison
            | IssueCode::ImpossibleNullTypeComparison
            | IssueCode::ParadoxicalCondition
            | IssueCode::RedundantLogicalOperation
            | IssueCode::RedundantNullCoalesce
            | IssueCode::RedundantIssetCheck
            | IssueCode::RedundantKeyCheck
            | IssueCode::ImpossibleKeyCheck
            | IssueCode::ImpossibleNonnullEntryCheck
            | IssueCode::UnreachableElseClause
            | IssueCode::MatchArmAlwaysTrue
            | IssueCode::UnreachableMatchArm
            | IssueCode::UnreachableMatchDefaultArm
            | IssueCode::AlwaysMatchingSwitchCase
            | IssueCode::UnreachableSwitchCase
            | IssueCode::UnreachableSwitchDefault
            | IssueCode::ImpossibleAssignment
            | IssueCode::DocblockTypeContradiction
            | IssueCode::RedundantConditionGivenDocblockType
            | IssueCode::NoValue)
    )
}

/// Compute the depth of the loop's assignment dependency graph, clamped to `maximum`.
///
/// The walk short-circuits as soon as `maximum` is reached, so deep graphs
/// cost O(maximum) work instead of traversing every chain down to the leaves.
fn get_assignment_map_depth(
    first_variable_id: Word,
    assignment_map: &mut BTreeMap<Word, BTreeSet<Word>>,
    maximum: usize,
) -> usize {
    if maximum == 0 {
        return 0;
    }

    let Some(assignment_variable_ids) = assignment_map.remove(&first_variable_id) else {
        return 0;
    };

    let mut max_depth = 0;
    for assignment_variable_id in assignment_variable_ids {
        let mut depth = 1;

        if depth < maximum && assignment_map.contains_key(&assignment_variable_id) {
            depth += get_assignment_map_depth(assignment_variable_id, assignment_map, maximum - 1);
        }

        if depth > max_depth {
            max_depth = depth;
            if max_depth >= maximum {
                return maximum;
            }
        }
    }

    max_depth
}

/// Check if a loop condition can evaluate to false with the initial variable types.
///
/// For simple comparisons like `$i < $n`, tests whether the types' bounds
/// allow the comparison to be false. For example, `int(0) < int<0, max>`
/// can be false when `$n = 0`.
#[allow(clippy::similar_names)]
fn can_condition_be_initially_false(
    pre_condition: &Expression<'_>,
    artifacts: &AnalysisArtifacts,
    loop_parent_context: &BlockContext<'_>,
) -> bool {
    let Expression::Binary(binary) = pre_condition else {
        return artifacts.get_expression_type(pre_condition).is_none_or(|ct| !ct.is_always_truthy());
    };

    match binary.operator {
        BinaryOperator::And(_) | BinaryOperator::LowAnd(_) => {
            return can_condition_be_initially_false(binary.lhs, artifacts, loop_parent_context)
                || can_condition_be_initially_false(binary.rhs, artifacts, loop_parent_context);
        }
        BinaryOperator::Or(_) | BinaryOperator::LowOr(_) => {
            return can_condition_be_initially_false(binary.lhs, artifacts, loop_parent_context)
                && can_condition_be_initially_false(binary.rhs, artifacts, loop_parent_context);
        }
        _ => {}
    }

    let (Some((left_lb, left_ub)), Some((right_lb, right_ub))) = (
        initial_int_bounds(binary.lhs, artifacts, loop_parent_context),
        initial_int_bounds(binary.rhs, artifacts, loop_parent_context),
    ) else {
        let is_ordering = matches!(
            binary.operator,
            BinaryOperator::LessThan(_)
                | BinaryOperator::LessThanOrEqual(_)
                | BinaryOperator::GreaterThan(_)
                | BinaryOperator::GreaterThanOrEqual(_)
        );

        return !is_ordering
            || matches!(unwrap_expression(binary.lhs), Expression::Literal(_))
            || matches!(unwrap_expression(binary.rhs), Expression::Literal(_));
    };

    match &binary.operator {
        BinaryOperator::LessThan(_) => match (left_ub, right_lb) {
            (None, _) | (_, None) => true,
            (Some(a), Some(b)) => a >= b,
        },
        BinaryOperator::LessThanOrEqual(_) => match (left_ub, right_lb) {
            (None, _) | (_, None) => true,
            (Some(a), Some(b)) => a > b,
        },
        BinaryOperator::GreaterThan(_) => match (left_lb, right_ub) {
            (None, _) | (_, None) => true,
            (Some(a), Some(b)) => a <= b,
        },
        BinaryOperator::GreaterThanOrEqual(_) => match (left_lb, right_ub) {
            (None, _) | (_, None) => true,
            (Some(a), Some(b)) => a < b,
        },
        _ => true,
    }
}

fn initial_int_bounds(
    expression: &Expression<'_>,
    artifacts: &AnalysisArtifacts,
    loop_parent_context: &BlockContext<'_>,
) -> Option<(Option<i64>, Option<i64>)> {
    if let Expression::UnaryPrefix(UnaryPrefix { operator, operand }) = expression
        && let Expression::Variable(Variable::Direct(variable)) = operand
        && let Some(value) =
            loop_parent_context.locals.get(&Word::from(variable.name)).and_then(|t| t.get_single_literal_int_value())
    {
        let value = match operator {
            UnaryPrefixOperator::PreIncrement(_) => value.checked_add(1)?,
            UnaryPrefixOperator::PreDecrement(_) => value.checked_sub(1)?,
            _ => return None,
        };

        return Some((Some(value), Some(value)));
    }

    artifacts.get_expression_type(expression)?.types.iter().find_map(|atomic| match atomic {
        TAtomic::Scalar(TScalar::Integer(integer)) => Some(integer.get_bounds()),
        TAtomic::Scalar(TScalar::Float(_)) => atomic
            .get_literal_float_value()
            .filter(|value| value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0)
            .map(|value| (Some(value as i64), Some(value as i64))),
        TAtomic::Scalar(TScalar::String(_)) => atomic
            .get_literal_string_value()
            .and_then(|value| std::str::from_utf8(value).ok()?.parse::<i64>().ok())
            .map(|value| (Some(value), Some(value))),
        _ => None,
    })
}

fn collect_condition_assignments<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    assignments: &mut Vec<(&'ast DirectVariable<'arena>, &'ast Expression<'arena>)>,
) {
    match expression {
        Expression::Parenthesized(parenthesized) => {
            collect_condition_assignments(parenthesized.expression, assignments)
        }
        Expression::UnaryPrefix(unary) => {
            if matches!(unary.operator, UnaryPrefixOperator::PreIncrement(_) | UnaryPrefixOperator::PreDecrement(_))
                && let Expression::Variable(Variable::Direct(variable)) = unary.operand
            {
                assignments.push((variable, expression));
            }

            collect_condition_assignments(unary.operand, assignments);
        }
        Expression::Binary(binary) => {
            collect_condition_assignments(binary.lhs, assignments);
            collect_condition_assignments(binary.rhs, assignments);
        }
        Expression::Assignment(assignment) if matches!(assignment.operator, AssignmentOperator::Assign(_)) => {
            if let Expression::Variable(Variable::Direct(variable)) = assignment.lhs {
                assignments.push((variable, assignment.rhs));
            }

            collect_condition_assignments(assignment.rhs, assignments);
        }
        _ => {}
    }
}

/// The variables a condition assigns whenever it is true: when an `&&` chain is true, each of its operands ran.
fn assigned_when_true(condition: &Expression<'_>) -> WordSet {
    if let Expression::Binary(binary) = unwrap_expression(condition)
        && matches!(binary.operator, BinaryOperator::And(_) | BinaryOperator::LowAnd(_))
    {
        let mut assigned = assigned_when_true(binary.lhs);
        assigned.extend(assigned_when_true(binary.rhs));

        return assigned;
    }

    let mut variables = ShortCircuitedVariables::default();
    variables.walk_expression(condition, &mut ());

    variables.assigned
}

fn get_unseeded_variables(
    statements: &[Statement<'_>],
    pre_conditions: &[&Expression<'_>],
    post_expressions: &[&Expression<'_>],
) -> (WordSet, WordSet) {
    let mut owners = NestedLoopOwners::default();
    for statement in statements {
        owners.walk_statement(statement, &mut ());
    }

    if owners.breaks_loop {
        return (WordSet::default(), WordSet::default());
    }

    for expression in pre_conditions.iter().chain(post_expressions) {
        owners.walk_expression(expression, &mut ());
    }

    let mut read = WordSet::default();
    let mut unseeded = WordSet::default();
    for expression in pre_conditions {
        collect_variables(Node::Expression(expression), &mut read);
    }

    let mut pending: Vec<&Statement<'_>> = statements.iter().rev().collect();
    while let Some(statement) = pending.pop() {
        if let Statement::Block(block) = statement {
            pending.extend(block.statements.iter().rev());
        } else if let Statement::Expression(expression_statement) = statement
            && let Expression::Assignment(assignment) = expression_statement.expression
            && matches!(assignment.operator, AssignmentOperator::Assign(_))
            && let Expression::Variable(Variable::Direct(variable)) = assignment.lhs
        {
            collect_variables(Node::Expression(assignment.rhs), &mut read);
            let variable = word(variable.name);
            if read.insert(variable) {
                unseeded.insert(variable);
            }
        } else {
            collect_variables(Node::Statement(statement), &mut read);
        }
    }

    let nested: WordSet = owners.owners.into_iter().filter_map(|(variable, owner)| owner.map(|_| variable)).collect();
    unseeded.extend(nested.iter().copied());
    (unseeded, nested)
}

fn collect_variables(node: Node<'_, '_>, variables: &mut WordSet) {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if let Node::DirectVariable(variable) = node {
            variables.insert(word(variable.name));
        }

        node.visit_children(|child| pending.push(child));
    }
}

#[derive(Default)]
struct NestedLoopOwners {
    depth: usize,
    breakable_depth: usize,
    current: u32,
    owners: WordMap<Option<u32>>,
    breaks_loop: bool,
}

impl NestedLoopOwners {
    fn enter(&mut self, span: Span) {
        if self.depth == 0 {
            self.current = span.start.offset;
        }

        self.depth += 1;
        self.breakable_depth += 1;
    }

    fn leave(&mut self) {
        self.depth -= 1;
        self.breakable_depth -= 1;
    }
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for NestedLoopOwners {
    fn walk_in_break(&mut self, r#break: &'ast Break<'arena>, _context: &mut ()) {
        let level = match r#break.level {
            None => 1,
            Some(Expression::Literal(Literal::Integer(integer))) => integer.value.unwrap_or(u64::MAX),
            Some(_) => u64::MAX,
        };

        if level > self.breakable_depth as u64 {
            self.breaks_loop = true;
        }
    }

    fn walk_in_switch(&mut self, _switch: &'ast Switch<'arena>, _context: &mut ()) {
        self.breakable_depth += 1;
    }

    fn walk_out_switch(&mut self, _switch: &'ast Switch<'arena>, _context: &mut ()) {
        self.breakable_depth -= 1;
    }

    fn walk_in_direct_variable(&mut self, variable: &'ast DirectVariable<'arena>, _context: &mut ()) {
        let owner = (self.depth > 0).then_some(self.current);
        self.owners
            .entry(word(variable.name))
            .and_modify(|existing| {
                if *existing != owner {
                    *existing = None;
                }
            })
            .or_insert(owner);
    }

    fn walk_foreach(&mut self, foreach: &'ast Foreach<'arena>, context: &mut ()) {
        self.walk_expression(foreach.expression, context);
        self.enter(foreach.span());
        self.walk_foreach_target(&foreach.target, context);
        self.walk_foreach_body(&foreach.body, context);
        self.leave();
    }

    fn walk_for(&mut self, r#for: &'ast For<'arena>, context: &mut ()) {
        for expression in r#for.initializations.iter().chain(r#for.conditions.iter()) {
            self.walk_expression(expression, context);
        }

        self.enter(r#for.span());
        for expression in r#for.increments.iter() {
            self.walk_expression(expression, context);
        }

        self.walk_for_body(&r#for.body, context);
        self.leave();
    }

    fn walk_while(&mut self, r#while: &'ast While<'arena>, context: &mut ()) {
        self.walk_expression(r#while.condition, context);
        self.enter(r#while.span());
        self.walk_while_body(&r#while.body, context);
        self.leave();
    }

    fn walk_do_while(&mut self, do_while: &'ast DoWhile<'arena>, context: &mut ()) {
        self.enter(do_while.span());
        self.walk_statement(do_while.statement, context);
        self.leave();
        self.walk_expression(do_while.condition, context);
    }
}

#[derive(Default)]
struct ShortCircuitedVariables {
    depth: usize,
    always: WordSet,
    sometimes: WordSet,
    assigned: WordSet,
}

impl ShortCircuitedVariables {
    fn mentions(&self, variable_id: Word) -> bool {
        let root = match variable_id.as_bytes().iter().position(|byte| matches!(byte, b'[' | b'-' | b':')) {
            Some(end) => word(&variable_id.as_bytes()[..end]),
            None => variable_id,
        };

        self.always.contains(&root) || self.sometimes.contains(&root)
    }
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for ShortCircuitedVariables {
    fn walk_in_direct_variable(&mut self, variable: &'ast DirectVariable<'arena>, _context: &mut ()) {
        (if self.depth == 0 { &mut self.always } else { &mut self.sometimes }).insert(word(variable.name));
    }

    fn walk_in_assignment(&mut self, assignment: &'ast Assignment<'arena>, _context: &mut ()) {
        if self.depth == 0
            && matches!(assignment.operator, AssignmentOperator::Assign(_))
            && let Expression::Variable(Variable::Direct(variable)) = assignment.lhs
        {
            self.assigned.insert(word(variable.name));
        }
    }

    fn walk_binary(&mut self, binary: &'ast Binary<'arena>, context: &mut ()) {
        let short_circuits = usize::from(matches!(
            binary.operator,
            BinaryOperator::And(_)
                | BinaryOperator::Or(_)
                | BinaryOperator::LowAnd(_)
                | BinaryOperator::LowOr(_)
                | BinaryOperator::NullCoalesce(_)
        ));
        self.walk_expression(binary.lhs, context);
        self.depth += short_circuits;
        self.walk_expression(binary.rhs, context);
        self.depth -= short_circuits;
    }

    fn walk_conditional(&mut self, conditional: &'ast Conditional<'arena>, context: &mut ()) {
        self.walk_expression(conditional.condition, context);
        self.depth += 1;
        if let Some(then) = conditional.then {
            self.walk_expression(then, context);
        }
        self.walk_expression(conditional.r#else, context);
        self.depth -= 1;
    }
}

pub(super) fn is_always_true_condition<A>(context: &Context<'_, '_, A>, expression: &Expression<'_>) -> bool
where
    A: Arena,
{
    match expression {
        Expression::Parenthesized(parenthesized) => is_always_true_condition(context, parenthesized.expression),
        Expression::UnaryPrefix(UnaryPrefix {
            operator: UnaryPrefixOperator::Negation(_) | UnaryPrefixOperator::Plus(_),
            operand,
        }) => {
            matches!(operand, Expression::Literal(Literal::Integer(_) | Literal::Float(_)))
                && is_always_true_condition(context, operand)
        }
        Expression::Literal(Literal::True(_)) => true,
        Expression::Literal(Literal::Integer(integer)) => integer.value != Some(0),
        Expression::Literal(Literal::Float(float)) => *float.value != 0.0,
        Expression::Literal(Literal::String(string)) => string.value.is_some_and(|value| !matches!(value, b"" | b"0")),
        Expression::ConstantAccess(constant) => context
            .codebase
            .get_constant(context.resolved_names.get(constant))
            .or_else(|| {
                (constant.name.is_local() && !context.resolved_names.is_imported(&constant.name))
                    .then(|| context.codebase.get_constant(constant.name.value()))
                    .flatten()
            })
            .and_then(|metadata| metadata.inferred_type.as_ref())
            .is_some_and(TUnion::is_always_truthy),
        _ => false,
    }
}

fn condition_needs_analyzed_types(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Call(_) => true,
        Expression::Parenthesized(parenthesized) => condition_needs_analyzed_types(parenthesized.expression),
        Expression::UnaryPrefix(unary) => condition_needs_analyzed_types(unary.operand),
        Expression::Binary(binary) => match binary.operator {
            BinaryOperator::Identical(_) | BinaryOperator::NotIdentical(_) => {
                [binary.lhs, binary.rhs].iter().any(|side| side.is_true() || side.is_false())
            }
            // A loose comparison with `null` keeps only the falsy values the operand's type can hold.
            BinaryOperator::Equal(_) | BinaryOperator::NotEqual(_) | BinaryOperator::AngledNotEqual(_) => {
                [binary.lhs, binary.rhs]
                    .iter()
                    .any(|side| matches!(unwrap_expression(side), Expression::Literal(Literal::Null(_))))
            }
            BinaryOperator::And(_) | BinaryOperator::Or(_) | BinaryOperator::LowAnd(_) | BinaryOperator::LowOr(_) => {
                let mut right_assignments = vec![];
                collect_condition_assignments(binary.rhs, &mut right_assignments);

                !right_assignments.is_empty()
                    || condition_needs_analyzed_types(binary.lhs)
                    || condition_needs_analyzed_types(binary.rhs)
            }
            _ => false,
        },
        Expression::Assignment(assignment) => condition_needs_analyzed_types(assignment.rhs),
        _ => false,
    }
}

fn has_relational_comparison(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Parenthesized(parenthesized) => has_relational_comparison(parenthesized.expression),
        Expression::Binary(binary) => match binary.operator {
            BinaryOperator::LessThan(_)
            | BinaryOperator::LessThanOrEqual(_)
            | BinaryOperator::GreaterThan(_)
            | BinaryOperator::GreaterThanOrEqual(_) => true,
            BinaryOperator::And(_) | BinaryOperator::LowAnd(_) => {
                has_relational_comparison(binary.lhs) || has_relational_comparison(binary.rhs)
            }
            _ => false,
        },
        _ => false,
    }
}

fn apply_pre_condition_to_loop_context<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    pre_condition: &Expression<'arena>,
    pre_condition_clauses: &mut Vec<Clause>,
    loop_context: &mut BlockContext<'ctx>,
    loop_parent_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    is_do: bool,
    first_application: bool,
    tested: bool,
) -> Result<WordSet, AnalysisError>
where
    A: Arena,
{
    let pre_condition_span = pre_condition.span();
    let pre_referenced_variable_ids = std::mem::take(&mut loop_context.conditionally_referenced_variable_ids);

    loop_context.flags.set_inside_conditional(tested);
    loop_context.flags.set_inside_loop_expressions(true);

    clean_expression(pre_condition, artifacts);
    pre_condition.analyze(context, loop_context, artifacts)?;

    loop_context.flags.set_inside_loop_expressions(false);
    loop_context.flags.set_inside_conditional(false);

    // Under `strict_arithmetic`, `$i < $count` keeps `$i` below `PHP_INT_MAX` once `$count` is known to be an int.
    if first_application
        && tested
        && (condition_needs_analyzed_types(pre_condition)
            || (context.settings.strict_arithmetic && has_relational_comparison(pre_condition)))
        && let Some(clauses) = get_formula(
            pre_condition_span,
            pre_condition_span,
            pre_condition,
            AssertionContext { loop_condition: true, ..context.get_assertion_context_from_block(loop_context) },
            artifacts,
            &context.settings.algebra_thresholds(),
            context.settings.formula_size_threshold,
        )
    {
        *pre_condition_clauses = clauses;
    }

    if first_application && tested {
        let condition_type = artifacts.get_expression_type(pre_condition);
        let is_always_falsy = condition_type.is_some_and(|ct| ct.is_always_falsy());
        let is_always_truthy = condition_type.is_some_and(|ct| ct.is_always_truthy());

        if is_always_falsy {
            if let Some(loop_scope) = artifacts.get_loop_scope_mut() {
                loop_scope.truthy_pre_conditions = false;
                loop_scope.condition_always_false = true;
            }
        } else if !is_always_truthy {
            // The condition is indeterminate (bool). Check if the loop condition
            // can be false with the initial variable values by testing the boundary
            // of integer ranges involved in the comparison.
            if can_condition_be_initially_false(pre_condition, artifacts, loop_parent_context)
                && let Some(loop_scope) = artifacts.get_loop_scope_mut()
            {
                loop_scope.truthy_pre_conditions = false;
            }
        }
    }

    let mut new_referenced_variable_ids = loop_context.conditionally_referenced_variable_ids.clone();
    merge_older_ids(&mut loop_context.conditionally_referenced_variable_ids, pre_referenced_variable_ids);

    let always_assigned_before_loop_body_variables =
        BlockContext::get_new_or_updated_locals(loop_context, loop_parent_context);

    if first_application && let Some(loop_scope) = artifacts.get_loop_scope_mut() {
        let mut short_circuited = ShortCircuitedVariables::default();
        short_circuited.walk_expression(pre_condition, &mut ());
        loop_scope.variables_defined_by_condition.extend(
            loop_context
                .locals
                .keys()
                .filter(|variable_id| {
                    !loop_parent_context.locals.contains_key(*variable_id)
                        && !variable_id.is_access_path()
                        && short_circuited.always.contains(*variable_id)
                })
                .copied(),
        );
    }

    if !tested {
        return Ok(always_assigned_before_loop_body_variables);
    }

    loop_context.clauses = saturate_shared_clauses(
        loop_parent_context.clauses.iter().cloned().chain(pre_condition_clauses.iter().cloned().map(Rc::new)),
        &context.settings.algebra_thresholds(),
    );

    let (reconcilable_while_types, active_while_types) = find_satisfying_assignments_iter(
        loop_context.clauses.iter().map(Rc::as_ref),
        Some(pre_condition_span),
        &mut new_referenced_variable_ids,
    );

    if !reconcilable_while_types.is_empty() {
        reconcile_keyed_types(
            context,
            &reconcilable_while_types,
            active_while_types,
            loop_context,
            &mut WordSet::default(),
            &new_referenced_variable_ids,
            &pre_condition_span,
            first_application,
            false,
        );
    }

    for variable_id in assigned_when_true(pre_condition) {
        if let Some(variable_type) = loop_context.locals.get_mut(&variable_id)
            && variable_type.possibly_undefined()
        {
            Rc::make_mut(variable_type).set_possibly_undefined(false, Some(false));
        }

        loop_context.possibly_undefined_variable_ids.remove(&variable_id);
    }

    if is_do {
        return Ok(WordSet::default());
    }

    if !loop_context.clauses.is_empty() {
        let mut loop_context_clauses = loop_context.clauses.clone();

        for variable_id in &always_assigned_before_loop_body_variables {
            loop_context_clauses = BlockContext::filter_clauses(context, *variable_id, loop_context_clauses, None);
        }

        loop_context.clauses = loop_context_clauses;
    }

    Ok(always_assigned_before_loop_body_variables)
}

fn update_loop_scope_contexts<'ctx, A>(
    loop_scope: &LoopScope,
    loop_context: &mut BlockContext<'ctx>,
    continue_context: &mut BlockContext<'ctx>,
    pre_outer_context: &BlockContext<'ctx>,
    context: &Context<'ctx, '_, A>,
    body_end_is_reached: bool,
) where
    A: Arena,
{
    if !body_end_is_reached {
        // Only `continue` paths start the next iteration: what a returning or throwing path assigned never gets there.
        for (variable_id, variable_type) in &mut continue_context.locals {
            if let Some(next_type) = loop_scope
                .possibly_redefined_loop_variables
                .get(variable_id)
                .or_else(|| pre_outer_context.locals.get(variable_id))
            {
                *variable_type = Rc::clone(next_type);
            }
        }
    }

    if loop_scope.final_actions.contains(ControlAction::Continue) {
        for variable_id in &loop_scope.forgotten_at_continues {
            continue_context.locals.remove(variable_id);
        }

        for (variable_id, variable_type) in &loop_scope.redefined_loop_variables {
            continue_context.locals.insert(*variable_id, Rc::clone(variable_type));
        }

        for (variable_id, variable_type) in &loop_scope.possibly_redefined_loop_variables {
            if continue_context.has_variable_atom(*variable_id) {
                continue_context.locals.insert(
                    *variable_id,
                    combine_union_types_rc(
                        unsafe {
                            // SAFETY: we know that variable_id exists in continue_context.locals.
                            continue_context.locals.get(variable_id).unwrap_unchecked()
                        },
                        variable_type,
                        context.codebase,
                        CombinerOptions::default(),
                    ),
                );
            }
        }
    } else {
        loop_context.locals.clone_from(&pre_outer_context.locals);
    }

    for (variable_id, pre_type) in &pre_outer_context.locals {
        if let Some(current_type) = continue_context.locals.get(variable_id)
            && current_type.is_never()
        {
            continue_context.locals.insert(*variable_id, Rc::clone(pre_type));
        }
    }
}

/// Analyzes the `foreach` iterator expression.
///
/// # Returns
///
/// A tuple containing:
///
/// - `bool`: `true` if the iterator is determined to always have at least one entry, `false` otherwise.
/// - `TUnion`: The combined type of the keys produced by the iterator.
/// - `TUnion`: The combined type of the values produced by the iterator.
///
/// Reports issues if the iterator type is problematic (e.g., null, scalar, non-traversable object).
fn analyze_iterator<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    iterator: &'ast Expression<'arena>,
    iterator_variable_id: Option<Word>,
    foreach: &'ast Foreach<'arena>,
) -> Result<(bool, TUnion, TUnion), AnalysisError>
where
    A: Arena,
{
    let was_inside_general_use = block_context.flags.inside_general_use();
    block_context.flags.set_inside_general_use(true);
    iterator.analyze(context, block_context, artifacts)?;
    block_context.flags.set_inside_general_use(was_inside_general_use);

    let iterator_type = if let Some(it_type) = artifacts.get_rc_expression_type(iterator).cloned() {
        it_type
    } else if let Some(var_type) = iterator_variable_id.and_then(|v| block_context.locals.get(&v).cloned()) {
        var_type
    } else {
        context.collector.report_with_code(
            IssueCode::UnknownIteratorType,
            Issue::error("Cannot determine the type of the expression provided to `foreach`.")
                .with_annotation(
                    Annotation::primary(iterator.span())
                        .with_message("The type of this expression is unknown here"),
                )
                .with_note(
                    "Foreach loops require an array or an object implementing `Traversable` to iterate over."
                )
                .with_help(
                    "Ensure the expression is well-defined and has a known iterable type. Check for undefined variables or unresolvable function calls."
                )
        );

        return Ok((false, get_mixed(), get_mixed()));
    };

    if iterator_type.is_never() {
        return Ok((false, get_never(), get_never()));
    }

    if iterator_type.is_null() {
        context.collector.report_with_code(
            IssueCode::NullIterator,
            Issue::error("Iterating over `null` in `foreach`.")
                .with_annotation(Annotation::primary(iterator.span()).with_message("This expression is `null`"))
                .with_annotation(Annotation::secondary(foreach.body.span()).with_message("This `foreach` will not be executed"))
                .with_note("In PHP, iterating over `null` with `foreach` behaves like iterating an empty array; the loop body will not execute")
                .with_note("This can hide uninitialized variables or logic errors.")
                .with_help("Ensure the expression is initialized to an array or a Traversable object. If `null` is a possible expected state, consider an explicit check before the loop (e.g., `if ($iterable !== null)`).")
        );

        return Ok((false, get_never(), get_never()));
    }

    if iterator_type.is_false() {
        context.collector.report_with_code(
            IssueCode::FalseIterator,
            Issue::error("Iterating over `false` in `foreach`.")
                .with_annotation(Annotation::primary(iterator.span()).with_message("This expression is `false`"))
                .with_annotation(Annotation::secondary(foreach.span()).with_message("This `foreach` will not be executed"))
                .with_note("In PHP, iterating over `false` with `foreach` behaves like iterating an empty array; the loop body will not execute.")
                .with_note("This often indicates a function call that failed or an unintended boolean value.")
                .with_help("Ensure the expression evaluates to an array or a Traversable object. Check the return value of functions if this `false` is unexpected.")
        );

        return Ok((false, get_arraykey(), get_never()));
    }

    if iterator_type.is_nullable() && !iterator_type.ignore_nullable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyNullIterator,
            Issue::warning(format!("Expression being iterated (type `{}`) might be `null` at runtime.", iterator_type.get_id()))
                .with_annotation(Annotation::primary(iterator.span()).with_message("This might be `null`"))
                .with_annotation(Annotation::secondary(foreach.span()).with_message("This `foreach` might not be executed"))
                .with_note("If this expression is `null`, it will be treated as an empty array, and the loop body will not execute.")
                .with_help("Consider checking for `null` before the loop if this is not intended."),
        );
    }

    if iterator_type.is_falsable() && !iterator_type.ignore_falsable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyFalseIterator,
            Issue::warning(format!("Expression being iterated (type `{}`) might be `false` at runtime.", iterator_type.get_id()))
                .with_annotation(Annotation::primary(iterator.span()).with_message("This might be `false`"))
                .with_annotation(Annotation::secondary(foreach.span()).with_message("This `foreach` might not be executed"))
                .with_note("If this expression is `false`, it will be treated as an empty array, and the loop body will not execute.")
                .with_help("Consider checking for `false` or truthiness before the loop if this is not intended."),
        );
    }

    let mut always_enters_loop = true;
    let mut key_type = None;
    let mut value_type = None;
    let mut has_valid_iterable_type = false;
    let mut invalid_atomic_ids = Vec::with_capacity(iterator_type.types.len());

    let mut iterator_atomics = Vec::with_capacity(iterator_type.types.len());
    let mut pending_atomics: Vec<&TAtomic> = iterator_type.types.iter().rev().collect();
    while let Some(atomic) = pending_atomics.pop() {
        match atomic {
            TAtomic::Derived(TDerived::Intersection(intersection)) => {
                pending_atomics.extend(intersection.get_base_type().types.iter().rev());
            }
            TAtomic::GenericParameter(generic_parameter) => {
                let intersected = generic_parameter.intersection_types.iter().flatten();
                if intersected.clone().any(|atomic| matches!(atomic, TAtomic::Object(_) | TAtomic::Iterable(_)))
                    && generic_parameter.get_constraint().types.iter().all(|atomic| {
                        atomic.is_mixed()
                            || matches!(atomic, TAtomic::Object(TObject::Any) | TAtomic::GenericParameter(_))
                    })
                {
                    pending_atomics.extend(intersected.rev());
                } else {
                    pending_atomics.extend(generic_parameter.get_constraint().types.iter().rev());
                }
            }
            _ => iterator_atomics.push(atomic),
        }
    }

    for iterator_atomic in iterator_atomics {
        match iterator_atomic {
            TAtomic::Null | TAtomic::Scalar(TScalar::Bool(TBool { value: Some(false) })) => {
                always_enters_loop = false;
            }
            TAtomic::Array(array) => {
                has_valid_iterable_type = true;
                if !array.is_non_empty() {
                    always_enters_loop = false;
                }

                let (k, v) = get_array_parameters(array, context.codebase);

                key_type = Some(add_optional_union_type(k, key_type.as_ref(), context.codebase));
                value_type = Some(add_optional_union_type(v, value_type.as_ref(), context.codebase));
            }
            TAtomic::Iterable(iterable) => {
                has_valid_iterable_type = true;
                always_enters_loop = false;

                key_type = Some(add_optional_union_type(
                    iterable.key_type.as_ref().clone(),
                    key_type.as_ref(),
                    context.codebase,
                ));

                value_type = Some(add_optional_union_type(
                    iterable.value_type.as_ref().clone(),
                    value_type.as_ref(),
                    context.codebase,
                ));
            }
            TAtomic::Object(object) => {
                let (obj_key_type, obj_value_type) = match object {
                    TObject::Any | TObject::WithProperties(_) | TObject::HasMethod(_) | TObject::HasProperty(_) => {
                        always_enters_loop = false;

                        context.collector.report_with_code(
                            IssueCode::GenericObjectIteration,
                            Issue::warning("Iterating over a generic `object`. This will iterate its public properties.")
                                .with_annotation(Annotation::primary(iterator.span()).with_message("Iterating a generic `object` type"))
                                .with_note("When `foreach` is used on a generic `object` whose specific class is unknown, PHP will attempt to iterate over its public properties. The keys will be property names (strings) and values their types (typically `mixed` from a static analysis perspective).")
                                .with_help("For predictable and type-safe iteration, ensure the object is an instance of a class implementing `Iterator` or `IteratorAggregate`.")
                        );

                        (get_string(), get_mixed())
                    }
                    TObject::Named(atomic_object) => {
                        always_enters_loop = false;

                        if let Some((k, v)) = get_iterable_parameters(iterator_atomic, context.codebase).or_else(|| {
                            atomic_object.intersection_types.iter().flat_map(|types| types.iter()).find_map(
                                |intersected| match intersected {
                                    TAtomic::GenericParameter(parameter) => parameter
                                        .get_constraint()
                                        .types
                                        .iter()
                                        .find_map(|bound| get_iterable_parameters(bound, context.codebase)),
                                    intersected => get_iterable_parameters(intersected, context.codebase),
                                },
                            )
                        }) {
                            record_iterator_protocol_throws(
                                context,
                                block_context,
                                atomic_object.name,
                                atomic_object.type_parameters.as_deref(),
                                iterator.span(),
                                foreach.target.key().is_some(),
                            );

                            (k, v)
                        } else {
                            let class_name = atomic_object.name;
                            let iterator_atomic_str = iterator_atomic.get_id();

                            context.collector.report_with_code(
                                IssueCode::NonIterableObjectIteration,
                                Issue::warning(format!(
                                    "Iterating over object of type `{class_name}` which does not implement `Iterator` or `IteratorAggregate`.",
                                ))
                                    .with_annotation(
                                        Annotation::primary(iterator.span()).with_message(format!("Iterating non-traversable object `{class_name}` of type `{iterator_atomic_str}`")),
                                    )
                                    .with_note(format!("PHP will iterate over the public properties of `{class_name}`."))
                                    .with_help("The keys will be property names (strings) and values will be their types (often `mixed` from a static analysis perspective).")
                                    .with_help("This might expose internal state or lead to unexpected behavior if properties change.")
                                    .with_help(format!("For controlled and type-safe iteration, implement the `Iterator` or `IteratorAggregate` interface on class `{class_name}`."))
                            );

                            (get_string(), get_mixed())
                        }
                    }
                    TObject::Enum(enum_instance) => {
                        let enum_name = enum_instance.get_name();
                        let enum_backing_type = context
                            .codebase
                            .get_enum(enum_instance.get_name().as_bytes())
                            .and_then(|class_like| class_like.enum_type.as_ref());

                        context.collector.report_with_code(
                            IssueCode::EnumIteration,
                            Issue::warning(format!("Iterating directly over the enum enum `{enum_name}`. This will yield its public properties.",))
                                .with_annotation(
                                    Annotation::primary(iterator.span()).with_message("This enum instance is being iterated directly"),
                                )
                                .with_note(format!(
                                    "PHP allows iterating an enum case instance like an object, which exposes its public properties: `name` (string){}.",
                                    if enum_backing_type.is_some() { " and `value` (its scalar backing value)" } else { "" },
                                ))
                                .with_note(format!("This is different from iterating through all defined cases of the `{enum_name}` enum using `{enum_name}::cases()`, where each item would be an enum case instance itself."))
                                .with_note(format!(
                                    "If you only need the properties of this specific instance, consider accessing them directly (e.g., `$instance->name`{}) for better clarity, unless iterating its few properties is explicitly intended.",
                                    if enum_backing_type.is_some() { ", `$instance->value`" } else { "" }
                                ))
                                .with_help(format!("If your goal is to loop through all defined cases of the `{enum_name}` enum, use `{enum_name}::cases()` instead (e.g., `foreach ({enum_name}::cases() as $case)`).")),
                        );

                        match enum_backing_type {
                            Some(backing_type) => (
                                TUnion::from_vec(vec![
                                    TAtomic::Scalar(TScalar::literal_string(word(b"name"))),
                                    TAtomic::Scalar(TScalar::literal_string(word(b"value"))),
                                ]),
                                TUnion::from_vec(vec![
                                    TAtomic::Scalar(TScalar::non_empty_string()),
                                    backing_type.clone(),
                                ]),
                            ),
                            None => (get_literal_string(word(b"name")), get_non_empty_string()),
                        }
                    }
                };

                has_valid_iterable_type = true;

                key_type = Some(add_optional_union_type(obj_key_type, key_type.as_ref(), context.codebase));
                value_type = Some(add_optional_union_type(obj_value_type, value_type.as_ref(), context.codebase));
            }
            _ => {
                let iterator_atomic_id = iterator_atomic.get_id();
                invalid_atomic_ids.push(iterator_atomic_id.to_string());
            }
        }
    }

    if !has_valid_iterable_type {
        let iterator_type_id_str = iterator_type.get_id();
        let problematic_types_str = if invalid_atomic_ids.is_empty() {
            format!("resolved to type `{iterator_type_id_str}` which is not iterable in this context")
        } else if invalid_atomic_ids.len() == 1 {
            format!("resolved to type `{}`, which is not iterable", invalid_atomic_ids[0])
        } else {
            format!(
                "could be one of the following non-iterable types: `{}` (overall type: `{}`)",
                invalid_atomic_ids.join("`, `"),
                iterator_type_id_str
            )
        };

        context.collector.report_with_code(
            IssueCode::InvalidIterator,
            Issue::error(format!(
                "The expression provided to `foreach` is not iterable. It {problematic_types_str}."
            ))
            .with_annotation(
                Annotation::primary(iterator.span())
                    .with_message("This expression cannot be iterated"),
            )
            .with_note(
                "A `foreach` loop requires an array or an object implementing the `Traversable` interface."
            )
            .with_note(
                "Attempting to iterate other types will result in a runtime error or the loop not executing."
            )
            .with_help(
                "Ensure the expression always evaluates to an array or a traversable object. Check variable types and function return values.",
            ),
        );

        return Ok((false, get_never(), get_never()));
    } else if !invalid_atomic_ids.is_empty() {
        let iterator_type_id_str = iterator_type.get_id();
        let problematic_types_list_str = invalid_atomic_ids.join("`, `");

        context.collector.report_with_code(
            IssueCode::PossiblyInvalidIterator,
            Issue::warning(format!(
                "The expression provided to `foreach` (type `{iterator_type_id_str}`) might not be iterable at runtime."
            ))
            .with_annotation(
                Annotation::primary(iterator.span())
                    .with_message("This expression has potentially non-iterable types"),
            )
            .with_note(format!(
                "It could evaluate to one of the following non-iterable types: `{problematic_types_list_str}`. If so, a runtime error will occur or the loop will not execute for that specific type."
            ))
            .with_help(
                "Ensure all possible types for this expression are iterable, or add checks to handle non-iterable cases before the loop. For analysis, key/value types will include `mixed` due to this uncertainty.",
            ),
        );

        return Ok((false, get_mixed(), get_mixed()));
    }
    // every atomic in the iterator type is iterable; no diagnostic needed

    Ok((always_enters_loop, key_type.unwrap_or_else(get_mixed), value_type.unwrap_or_else(get_mixed)))
}

/// Opens an integer bound that grew between two loop passes, and generalises string literals that
/// keep growing, so a counter or a built string does not end up as a finite set of literals.
/// Array values are widened the same way.
fn widen_growing_integers(codebase: &CodebaseMetadata, current: &TUnion, previous: &TUnion) -> Option<TUnion> {
    let depth = array_depth(current);
    if depth > GROWING_ARRAY_DEPTH_LIMIT && depth > array_depth(previous) {
        // A type that already holds the deeper one, such as a recursive alias, needs no widening.
        if union_comparator::is_contained(codebase, current, previous) {
            return Some(previous.clone());
        }

        return Some(
            current.clone_with_types(
                current
                    .types
                    .iter()
                    .map(|atomic| match atomic {
                        TAtomic::Array(TArray::List(list)) => TAtomic::Array(TArray::List(TList {
                            non_empty: list.non_empty,
                            ..TList::new(Arc::new(get_mixed()))
                        })),
                        TAtomic::Array(TArray::Keyed(keyed)) => TAtomic::Array(TArray::Keyed(TKeyedArray {
                            non_empty: keyed.non_empty,
                            ..TKeyedArray::new_with_parameters(Arc::new(get_arraykey()), Arc::new(get_mixed()))
                        })),
                        atomic => atomic.clone(),
                    })
                    .collect(),
            ),
        );
    }

    fn bounds<'union>(atomics: impl Iterator<Item = &'union TAtomic>) -> Option<(Option<i64>, Option<i64>)> {
        let mut result: Option<(Option<i64>, Option<i64>)> = None;
        for atomic in atomics {
            let TAtomic::Scalar(TScalar::Integer(integer)) = atomic else {
                continue;
            };

            let (lower, upper) = integer.get_bounds();
            result = Some(match result {
                None => (lower, upper),
                Some((previous_lower, previous_upper)) => {
                    (previous_lower.zip(lower).map(|(a, b)| a.min(b)), previous_upper.zip(upper).map(|(a, b)| a.max(b)))
                }
            });
        }

        result
    }

    let mut changed = false;
    let mut widen_ints = false;
    let mut types = Vec::with_capacity(current.types.len());

    if let (Some((lower, upper)), Some((previous_lower, previous_upper))) =
        (bounds(current.types.iter()), bounds(previous.types.iter()))
        && current.types.iter().filter(|atomic| atomic.is_int()).count() > 1
    {
        let new_lower = if previous_lower.zip(lower).is_some_and(|(p, c)| c < p) { None } else { lower };
        let new_upper = if previous_upper.zip(upper).is_some_and(|(p, c)| c > p) { None } else { upper };
        if new_lower != lower || new_upper != upper {
            changed = true;
            widen_ints = true;
            types.push(TAtomic::Scalar(TScalar::Integer(TInteger::from_bounds(new_lower, new_upper))));
        }
    }

    let literal_strings = |union: &TUnion| -> Vec<Word> {
        union
            .types
            .iter()
            .filter_map(|atomic| match atomic {
                TAtomic::Scalar(TScalar::String(string)) => string.get_known_literal_value().map(word),
                _ => None,
            })
            .collect()
    };

    let current_strings = literal_strings(current);
    let previous_strings = literal_strings(previous);
    let widen_strings = current_strings.len() > 1
        && !previous_strings.is_empty()
        && current_strings.iter().any(|literal| !previous_strings.contains(literal));
    if widen_strings {
        changed = true;
        let non_empty = current_strings.iter().all(|literal| !literal.is_empty());
        types.push(TAtomic::Scalar(TScalar::String(TString::unspecified_literal(non_empty))));
    }

    let literal_floats = |union: &TUnion| -> Vec<TFloat> {
        union
            .types
            .iter()
            .filter_map(|atomic| match atomic {
                TAtomic::Scalar(TScalar::Float(float @ TFloat::Literal(_))) => Some(*float),
                _ => None,
            })
            .collect()
    };

    let current_floats = literal_floats(current);
    let previous_floats = literal_floats(previous);
    let widen_floats = current_floats.len() > 1
        && !previous_floats.is_empty()
        && current_floats.iter().any(|literal| !previous_floats.contains(literal));
    if widen_floats {
        changed = true;
        types.push(TAtomic::Scalar(TScalar::float()));
    }

    let previous_value = previous.types.iter().find_map(|atomic| match atomic {
        TAtomic::Array(TArray::Keyed(keyed)) => keyed.parameters.as_ref().map(|(_, value)| value.as_ref()),
        TAtomic::Array(TArray::List(list)) => Some(list.element_type.as_ref()),
        _ => None,
    });

    for atomic in current.types.iter() {
        if (widen_ints && atomic.is_int())
            || (widen_strings
                && matches!(atomic, TAtomic::Scalar(TScalar::String(string)) if string.get_known_literal_value().is_some()))
            || (widen_floats && matches!(atomic, TAtomic::Scalar(TScalar::Float(TFloat::Literal(_)))))
        {
            continue;
        }

        let widened = previous_value.and_then(|previous_value| match atomic {
            TAtomic::Array(TArray::Keyed(keyed)) => {
                let (key, value) = keyed.parameters.as_ref()?;
                let widened_value = widen_growing_integers(codebase, value, previous_value)?;
                let mut keyed = keyed.clone();
                keyed.parameters = Some((Arc::clone(key), Arc::new(widened_value)));
                Some(TAtomic::Array(TArray::Keyed(keyed)))
            }
            TAtomic::Array(TArray::List(list)) => {
                let widened_value = widen_growing_integers(codebase, &list.element_type, previous_value)?;
                let mut list = list.clone();
                list.element_type = Arc::new(widened_value);
                Some(TAtomic::Array(TArray::List(list)))
            }
            _ => None,
        });

        changed |= widened.is_some();
        types.push(widened.unwrap_or_else(|| atomic.clone()));
    }

    changed.then(|| current.clone_with_types(types))
}

const GROWING_ARRAY_DEPTH_LIMIT: usize = 3;

fn array_depth(union: &TUnion) -> usize {
    union
        .types
        .iter()
        .map(|atomic| match atomic {
            TAtomic::Array(TArray::List(list)) => {
                1 + list
                    .known_elements
                    .iter()
                    .flat_map(|elements| elements.values())
                    .map(|(_, value)| array_depth(value))
                    .fold(array_depth(&list.element_type), usize::max)
            }
            TAtomic::Array(TArray::Keyed(keyed)) => {
                1 + keyed
                    .known_items
                    .iter()
                    .flat_map(|items| items.values())
                    .map(|(_, value)| array_depth(value))
                    .fold(keyed.parameters.as_ref().map_or(0, |(_, value)| array_depth(value)), usize::max)
            }
            _ => 0,
        })
        .max()
        .unwrap_or(0)
}

fn record_iterator_protocol_throws<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    class_name: Word,
    type_parameters: Option<&[TUnion]>,
    span: Span,
    include_key: bool,
) where
    A: Arena,
{
    if !context.settings.find_overly_wide_throw_types {
        return;
    }

    let mut visited_classes = Vec::new();
    record_iterator_protocol_throws_recursive(
        context,
        block_context,
        class_name,
        type_parameters,
        span,
        include_key,
        &mut visited_classes,
    );
}

fn record_iterator_protocol_throws_recursive<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    class_name: Word,
    type_parameters: Option<&[TUnion]>,
    span: Span,
    include_key: bool,
    visited_classes: &mut Vec<(Word, Option<Vec<TUnion>>)>,
) where
    A: Arena,
{
    let Some(class_metadata) = context.codebase.get_class_like(class_name.as_bytes()) else {
        return;
    };

    let type_parameters_key = type_parameters.map(|types| types.to_vec());
    if visited_classes.len() >= MAX_ITERATOR_PROTOCOL_RECURSION_DEPTH
        || visited_classes.iter().any(|(visited_class, visited_type_parameters)| {
            visited_class == &class_metadata.name && visited_type_parameters == &type_parameters_key
        })
    {
        return;
    }
    visited_classes.push((class_metadata.name, type_parameters_key));

    if context.codebase.is_instance_of(class_name.as_bytes(), b"Iterator") {
        record_iterator_method_throws(context, block_context, class_name, type_parameters, span, include_key);
        let _ = visited_classes.pop();
        return;
    }

    if !context.codebase.is_instance_of(class_name.as_bytes(), b"IteratorAggregate") {
        let _ = visited_classes.pop();
        return;
    }

    record_method_throws(context, block_context, class_name, type_parameters, b"getiterator", span);

    let Some(return_type) =
        get_iterator_method_return_type(context.codebase, class_metadata, type_parameters, b"getiterator")
    else {
        let _ = visited_classes.pop();
        return;
    };

    for atomic_type in return_type.types.iter() {
        for returned_class in atomic_type.get_all_object_names() {
            if !context.codebase.is_instance_of(returned_class.as_bytes(), b"Iterator")
                && !context.codebase.is_instance_of(returned_class.as_bytes(), b"IteratorAggregate")
            {
                continue;
            }

            let returned_type_parameters = match atomic_type {
                TAtomic::Object(TObject::Named(named_object)) if named_object.name == returned_class => {
                    named_object.type_parameters.as_deref()
                }
                _ => None,
            };

            record_iterator_protocol_throws_recursive(
                context,
                block_context,
                returned_class,
                returned_type_parameters,
                span,
                include_key,
                visited_classes,
            );
        }
    }

    let _ = visited_classes.pop();
}

fn record_iterator_method_throws<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    class_name: Word,
    type_parameters: Option<&[TUnion]>,
    span: Span,
    include_key: bool,
) where
    A: Arena,
{
    let methods: &[&[u8]] = if include_key {
        &[b"current", b"key", b"next", b"rewind", b"valid"]
    } else {
        &[b"current", b"next", b"rewind", b"valid"]
    };

    for method_name in methods {
        record_method_throws(context, block_context, class_name, type_parameters, method_name, span);
    }
}

fn record_method_throws<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    class_name: Word,
    type_parameters: Option<&[TUnion]>,
    method_name: &[u8],
    span: Span,
) where
    A: Arena,
{
    let Some(class_metadata) = context.codebase.get_class_like(class_name.as_bytes()) else {
        return;
    };

    let Some(method_metadata) = context.codebase.get_declaring_method(class_name.as_bytes(), method_name) else {
        return;
    };

    let has_only_inherited_throws = method_metadata.thrown_types.iter().all(|thrown_type| thrown_type.inferred);
    // A final class fixes this implementation, so inherited throw contracts do not apply here.
    let is_final_implementation = class_metadata.flags.is_final() && has_only_inherited_throws;
    let thrown_types: &[_] = if is_final_implementation {
        &[]
    } else {
        context.codebase.get_function_like_thrown_types(Some(class_metadata), method_metadata)
    };

    for thrown_type in thrown_types {
        let mut thrown_type_union = thrown_type.type_union.clone();
        if thrown_type_union.has_template_types() {
            let mut template_result = TemplateResult::default();
            for node in thrown_type_union.get_all_child_nodes() {
                if let TypeRef::Atomic(TAtomic::GenericParameter(parameter)) = node
                    && let GenericParent::ClassLike(defining_class) = parameter.defining_entity
                    && let Some(template_type) = get_specialized_template_type(
                        context.codebase,
                        parameter.parameter_name,
                        defining_class,
                        class_metadata,
                        type_parameters,
                    )
                {
                    template_result.add_lower_bound(parameter.parameter_name, parameter.defining_entity, template_type);
                }
            }

            if !template_result.lower_bounds.is_empty() {
                thrown_type_union =
                    inferred_type_replacer::replace(&thrown_type_union, &template_result, context.codebase);
            }
        }

        for atomic_type in thrown_type_union.types.iter() {
            if !atomic_type.extends_or_implements(context.codebase, b"Throwable") {
                continue;
            }

            for thrown_atomic in get_throw_type_atomics(atomic_type) {
                if is_structural_throw_type(&thrown_atomic)
                    && thrown_atomic.extends_or_implements(context.codebase, b"Throwable")
                {
                    let thrown_generic = PossiblyThrownGenericException {
                        object_names: get_throw_type_object_names(context.codebase, &thrown_atomic),
                        atomic_type: thrown_atomic,
                        span,
                    };
                    block_context.possibly_thrown_generic_exceptions_for_too_wide.insert(thrown_generic);
                } else {
                    for exception_name in thrown_atomic.get_all_object_names() {
                        block_context
                            .possibly_thrown_exceptions_for_too_wide
                            .entry(exception_name)
                            .or_default()
                            .insert(span);
                    }
                }
            }
        }
    }
}

fn combine_loop_types(
    left: &TUnion,
    right: &TUnion,
    codebase: &CodebaseMetadata,
    options: CombinerOptions,
    preserve_array_shapes: bool,
) -> TUnion {
    if preserve_array_shapes {
        return combine_union_types_preserving_array_shapes(left, right, codebase, options);
    }

    combine_union_types(left, right, codebase, options)
}

/// Removes generic keyed arrays from a union when their value parameter shape is a
/// strict subset of a list element shape in the same union.
///
/// These generic keyed arrays arise from assignments on empty arrays inside conditional
/// branches (e.g., `$arr[$key]['values'][] = ...` on `array{}`). They produce imprecise
/// value types that incorrectly mark shape keys as possibly-undefined when combined
/// with more precise list element types.
fn simplify_generic_subset_arrays(union: TUnion) -> TUnion {
    if union.types.len() <= 1 {
        return union;
    }

    // Collect known_items from list element shapes in this union
    let list_element_items: Vec<_> = union
        .types
        .iter()
        .filter_map(|atomic| {
            if let TAtomic::Array(TArray::List(list)) = atomic
                && list.element_type.types.len() == 1
                && let Some(TAtomic::Array(TArray::Keyed(keyed_element))) = list.element_type.types.first()
            {
                return keyed_element.get_known_items();
            }

            None
        })
        .collect();

    if list_element_items.is_empty() {
        return union;
    }

    let original_len = union.types.len();
    let types: Vec<TAtomic> = union
        .types
        .iter()
        .filter(|atomic| {
            if let TAtomic::Array(TArray::Keyed(keyed)) = atomic
                && keyed.get_known_items().is_none()
                && let Some(params) = keyed.get_generic_parameters()
                && params.1.types.len() == 1
                && let Some(TAtomic::Array(TArray::Keyed(value_shape))) = params.1.types.first()
                && let Some(param_items) = value_shape.get_known_items()
            {
                return !list_element_items.iter().any(|list_items| {
                    param_items.keys().all(|k| list_items.contains_key(k)) && param_items.len() < list_items.len()
                });
            }

            true
        })
        .cloned()
        .collect();

    if types.len() == original_len {
        return union;
    }

    TUnion::from_vec(types)
}
