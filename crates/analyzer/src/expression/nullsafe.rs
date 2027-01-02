use std::rc::Rc;

use mago_allocator::Arena;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::get_null;
use mago_codex::ttype::union::TUnion;
use mago_syntax::cst::Access;
use mago_syntax::cst::Call;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Node;
use mago_word::Word;
use mago_word::WordMap;

use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::scope::control_action::ControlActionSet;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_non_nullsafe_expression_id;
use crate::utils::expression::merge_conditional_locals;

pub(crate) struct NullsafeOperands {
    narrowed: Vec<(Word, Option<Rc<TUnion>>, Rc<TUnion>)>,
    null_receiver: Option<Word>,
    skipped: Option<SkippedState>,
}

struct SkippedState {
    locals: WordMap<Rc<TUnion>>,
    has_returned: bool,
    control_actions: ControlActionSet,
}

pub(crate) fn enter_nullsafe_operands<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &AnalysisArtifacts,
    object: &Expression<'arena>,
    is_null_safe: bool,
    have_effects: impl FnOnce() -> bool,
) -> Option<NullsafeOperands>
where
    A: Arena,
{
    let mut narrowed = vec![];
    let mut nullable_receivers = 0;
    let mut null_receiver = None;
    let mut receiver = if is_null_safe { Some(object) } else { get_nullsafe_receiver(object) };
    while let Some(expression) = receiver {
        let id = get_block_expression_id(expression, context, block_context);
        let receiver_type = id
            .and_then(|id| block_context.locals.get(&id))
            .or_else(|| artifacts.get_rc_expression_type(expression))
            .cloned();

        if receiver_type.as_ref().is_none_or(|receiver_type| receiver_type.can_be_null()) {
            nullable_receivers += 1;
            null_receiver = id;

            if let (Some(id), Some(receiver_type)) = (id, receiver_type) {
                let non_null = Rc::new(receiver_type.to_non_nullable());
                narrowed.extend(
                    std::iter::once(id)
                        .chain(get_non_nullsafe_expression_id(id))
                        .map(|id| (id, block_context.locals.get(&id).cloned(), Rc::clone(&non_null))),
                );
            }
        }

        receiver = get_nullsafe_receiver(expression);
    }

    if nullable_receivers == 0 {
        return None;
    }

    let skipped = have_effects().then(|| SkippedState {
        locals: block_context.locals.clone(),
        has_returned: block_context.flags.has_returned(),
        control_actions: block_context.control_actions.clone(),
    });

    for (id, _, non_null) in &narrowed {
        block_context.locals.insert(*id, Rc::clone(non_null));
    }

    Some(NullsafeOperands { narrowed, null_receiver: null_receiver.filter(|_| nullable_receivers == 1), skipped })
}

pub(crate) fn leave_nullsafe_operands<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    operands: Option<NullsafeOperands>,
) where
    A: Arena,
{
    let Some(NullsafeOperands { narrowed, null_receiver, mut skipped }) = operands else {
        return;
    };

    if let Some(skipped) = skipped.take_if(|skipped| block_context.flags.has_returned() && !skipped.has_returned) {
        block_context.locals = skipped.locals;
        block_context.flags.set_has_returned(false);
        block_context.control_actions = skipped.control_actions;
        if let Some(receiver) = null_receiver {
            block_context.locals.insert(receiver, Rc::new(get_null()));
        }

        return;
    }

    for (id, previous, non_null) in narrowed {
        let Some(current) = block_context.locals.get(&id) else {
            continue;
        };

        if Rc::ptr_eq(current, &non_null) {
            match previous {
                Some(previous) => block_context.locals.insert(id, previous),
                None => block_context.locals.remove(&id),
            };
        } else if let Some(skipped) = &mut skipped {
            if null_receiver == Some(id) {
                skipped.locals.insert(id, Rc::new(get_null()));
            }
        } else if !current.can_be_null() {
            let current = add_optional_union_type(current.as_ref().clone(), Some(&get_null()), context.codebase);
            block_context.locals.insert(id, Rc::new(current));
        }
    }

    if let Some(skipped) = skipped {
        merge_conditional_locals(context, block_context, &skipped.locals);
    }
}

pub(crate) fn is_short_circuited(object: &Expression<'_>, is_null_safe: bool, artifacts: &AnalysisArtifacts) -> bool {
    artifacts
        .get_expression_type(object)
        .is_some_and(|object_type| object_type.is_null() && (is_null_safe || object_type.has_nullsafe_null()))
}

pub(crate) fn get_short_circuited_type() -> TUnion {
    let mut null = get_null();
    null.set_nullsafe_null(true);
    null
}

pub(crate) fn has_null_receiver<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    chain: &Expression<'arena>,
) -> bool
where
    A: Arena,
{
    std::iter::successors(get_nullsafe_receiver(chain), |receiver| get_nullsafe_receiver(receiver)).any(|receiver| {
        get_block_expression_id(receiver, context, block_context)
            .and_then(|id| block_context.locals.get(&id))
            .is_some_and(|receiver_type| receiver_type.is_null())
    })
}

pub(crate) fn has_effects(node: Node<'_, '_>) -> bool {
    if matches!(
        node,
        Node::Assignment(_)
            | Node::UnaryPostfix(_)
            | Node::Call(_)
            | Node::Instantiation(_)
            | Node::Construct(_)
            | Node::Throw(_)
            | Node::Yield(_)
            | Node::Pipe(_)
    ) || matches!(node, Node::UnaryPrefix(unary) if unary.operator.is_increment_or_decrement())
    {
        return true;
    }

    let mut found = false;
    node.visit_children(|child| found = found || has_effects(child));
    found
}

fn get_nullsafe_receiver<'ast, 'arena>(mut expression: &'ast Expression<'arena>) -> Option<&'ast Expression<'arena>> {
    loop {
        expression = match expression {
            Expression::Call(Call::NullSafeMethod(call)) => return Some(call.object),
            Expression::Access(Access::NullSafeProperty(access)) => return Some(access.object),
            Expression::Call(Call::Method(call)) => call.object,
            Expression::Call(Call::StaticMethod(call)) => call.class,
            Expression::Access(Access::Property(access)) => access.object,
            Expression::Access(Access::StaticProperty(access)) => access.class,
            Expression::ArrayAccess(access) => access.array,
            Expression::Parenthesized(parenthesized) => parenthesized.expression,
            _ => return None,
        };
    }
}
