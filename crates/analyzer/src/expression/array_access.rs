use mago_allocator::Arena;
use std::rc::Rc;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_mixed;
use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::ArrayAccess;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Node;
use mago_syntax::cst::Variable;
use mago_word::concat_word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::binary::arithmetic::report_fractional_float_operand;
use crate::expression::nullsafe::enter_nullsafe_operands;
use crate::expression::nullsafe::get_short_circuited_type;
use crate::expression::nullsafe::has_effects;
use crate::expression::nullsafe::has_null_receiver;
use crate::expression::nullsafe::is_short_circuited;
use crate::expression::nullsafe::leave_nullsafe_operands;
use crate::utils::expression::array::as_possibly_undefined;
use crate::utils::expression::array::get_array_target_type_given_index;
use crate::utils::expression::array::may_lack_checked_item;
use crate::utils::expression::expression_has_observable_side_effect;
use crate::utils::expression::expression_is_nullsafe;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_index_id;
use crate::utils::expression::may_reassign_access_chain;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for ArrayAccess<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let extended_var_id = get_block_expression_id(self.array, context, block_context);
        let keyed_array_var_id = extended_var_id.and_then(|array_id| {
            get_index_id(
                self.index,
                block_context.scope.get_class_like_name(),
                context.resolved_names,
                Some(context.codebase),
            )
            .map(|index| concat_word!(array_id.as_bytes(), b"[", index.as_bytes(), b"]"))
        });
        let saved_narrowed_type = if matches!(self.index, Expression::UnaryPostfix(_)) {
            keyed_array_var_id.as_ref().and_then(|k| block_context.locals.get(k).cloned())
        } else {
            None
        };

        let analyze_array_first = if is_delayed_fetch(self.array) {
            expression_is_nullsafe(self.array)
                && (!expression_has_observable_side_effect(self.index)
                    || has_null_receiver(context, block_context, self.array))
        } else {
            is_plain_offset(self.index)
                || has_effects(Node::Expression(self.array))
                || !may_reassign_access_chain(self.array, std::iter::once(self.index))
        };
        if analyze_array_first {
            let was_inside_general_use = block_context.flags.inside_general_use();
            block_context.flags.set_inside_general_use(true);
            self.array.analyze(context, block_context, artifacts)?;
            block_context.flags.set_inside_general_use(was_inside_general_use);

            if is_short_circuited(self.array, false, artifacts) {
                artifacts.set_expression_type(self, get_short_circuited_type());

                return Ok(());
            }
        }

        let was_inside_isset = block_context.flags.inside_isset();
        let was_inside_general_use = block_context.flags.inside_general_use();
        let was_inside_unset = block_context.flags.inside_unset();
        let was_inside_reference = block_context.flags.inside_reference();
        let was_inside_variable_reference = block_context.flags.inside_variable_reference();

        block_context.flags.set_inside_isset(false);
        block_context.flags.set_inside_general_use(true);
        block_context.flags.set_inside_unset(false);
        block_context.flags.set_inside_reference(false);
        block_context.flags.set_inside_variable_reference(false);

        let nullsafe_operands = enter_nullsafe_operands(context, block_context, artifacts, self.array, false, || {
            has_effects(Node::Expression(self.index))
        });
        self.index.analyze(context, block_context, artifacts)?;
        let may_skip_index = nullsafe_operands.is_some();
        leave_nullsafe_operands(context, block_context, nullsafe_operands);

        block_context.flags.set_inside_isset(was_inside_isset);
        block_context.flags.set_inside_unset(was_inside_unset);
        block_context.flags.set_inside_general_use(was_inside_general_use);
        block_context.flags.set_inside_reference(was_inside_reference);
        block_context.flags.set_inside_variable_reference(was_inside_variable_reference);

        let index_type =
            artifacts.get_rc_expression_type(&self.index).cloned().unwrap_or_else(|| Rc::new(get_arraykey()));

        if !analyze_array_first {
            let was_inside_general_use = block_context.flags.inside_general_use();
            block_context.flags.set_inside_general_use(true);
            self.array.analyze(context, block_context, artifacts)?;
            block_context.flags.set_inside_general_use(was_inside_general_use);
        }

        if artifacts
            .get_expression_type(self.array)
            .is_some_and(|container| container.has_array() || container.has_string())
        {
            report_fractional_float_operand(context, self.index.span(), &index_type, "This array key");
        }

        if may_skip_index && index_type.is_never() {
            artifacts.set_expression_type(self, get_short_circuited_type());

            return Ok(());
        }

        let isset_on_unlisted_offset = was_inside_isset
            && !block_context.flags.inside_coalesce()
            && keyed_array_var_id.is_some_and(|id| memchr::memmem::find(id.as_bytes(), b"[$").is_none())
            && artifacts.get_expression_type(self.array).is_some_and(|container| {
                container.types.iter().all(|atomic| {
                    matches!(
                        atomic,
                        TAtomic::Array(
                            TArray::Keyed(TKeyedArray { known_items: None, .. })
                                | TArray::List(TList { known_elements: None, .. })
                        )
                    )
                })
            });

        if !isset_on_unlisted_offset
            && let Some(keyed_array_var_id) = &keyed_array_var_id
            && block_context.has_variable_atom(*keyed_array_var_id)
            && let Some(array_access_type) = block_context.locals.get(keyed_array_var_id).cloned()
        {
            let is_variable_key = memchr::memmem::find(keyed_array_var_id.as_bytes(), b"[$").is_some();
            if is_variable_key || !array_access_type.possibly_undefined() {
                let is_unproven = !is_variable_key
                    && index_type.get_single_array_key().is_some_and(|key| {
                        artifacts
                            .get_expression_type(self.array)
                            .is_some_and(|container| may_lack_checked_item(container, &key))
                    });
                let array_access_type =
                    if is_unproven { Rc::new(as_possibly_undefined(&array_access_type)) } else { array_access_type };
                artifacts.set_rc_expression_type(self, array_access_type);

                return Ok(());
            }
        }

        if let Some(saved_type) = saved_narrowed_type {
            let is_variable_key =
                keyed_array_var_id.as_ref().is_some_and(|k| memchr::memmem::find(k.as_bytes(), b"[$").is_some());
            if is_variable_key || !saved_type.possibly_undefined() {
                artifacts.set_rc_expression_type(self, saved_type);

                return Ok(());
            }
        }

        let container_type = artifacts.get_rc_expression_type(&self.array).cloned();

        if let Some(container_type) = container_type {
            let access_type = Rc::new(
                get_array_target_type_given_index(
                    context,
                    block_context,
                    self.span(),
                    self.array.span(),
                    Some(self.index.span()),
                    &container_type,
                    &index_type,
                    block_context.flags.inside_reference(),
                    extended_var_id,
                    None,
                    container_type.can_be_null() && expression_is_nullsafe(self.array),
                )
                .with_from_docblock(container_type.from_docblock() || index_type.from_docblock()),
            );

            if let Some(keyed_array_var_id) = &keyed_array_var_id {
                let can_store_result = block_context.flags.inside_assignment() || !container_type.is_mixed();

                if !block_context.flags.inside_isset()
                    && can_store_result
                    && memchr::memmem::find(keyed_array_var_id.as_bytes(), b"[$").is_some()
                    && !block_context.locals.contains_key(keyed_array_var_id)
                {
                    block_context.locals.insert(*keyed_array_var_id, Rc::clone(&access_type));
                }
            }

            artifacts.set_rc_expression_type(self, access_type);
        } else {
            artifacts.set_expression_type(self, get_mixed());
        }

        Ok(())
    }
}

pub(crate) const fn is_delayed_fetch(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Parenthesized(parenthesized) => is_delayed_fetch(parenthesized.expression),
        Expression::Variable(Variable::Indirect(variable)) => is_plain_offset(variable.expression),
        Expression::Variable(_) | Expression::Access(Access::StaticProperty(_) | Access::ClassConstant(_)) => true,
        Expression::Access(Access::Property(access)) => {
            is_delayed_fetch(access.object) && is_plain_selector(&access.property)
        }
        Expression::Access(Access::NullSafeProperty(access)) => {
            is_delayed_fetch(access.object) && is_plain_selector(&access.property)
        }
        Expression::ArrayAccess(access) => is_delayed_fetch(access.array) && is_plain_offset(access.index),
        Expression::ArrayAppend(append) => is_delayed_fetch(append.array),
        _ => false,
    }
}

const fn is_plain_selector(selector: &ClassLikeMemberSelector<'_>) -> bool {
    match selector {
        ClassLikeMemberSelector::Expression(selector) => is_plain_offset(selector.expression),
        _ => true,
    }
}

const fn is_plain_offset(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Parenthesized(parenthesized) => is_plain_offset(parenthesized.expression),
        Expression::UnaryPrefix(unary) => matches!(unary.operand, Expression::Literal(_)),
        Expression::Variable(Variable::Direct(_))
        | Expression::Literal(_)
        | Expression::ConstantAccess(_)
        | Expression::MagicConstant(_)
        | Expression::Access(Access::ClassConstant(_)) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = using_generic_parameter_as_index,
        code = indoc! {"
            <?php

            /**
             * @template T as string|lowercase-string
             *
             * @param array<T, bool> $old
             * @param array<T, bool> $new
             * @return array<T, bool>
             */
            function mergeThreadData(array $old, array $new): array {
                foreach ($new as $name => $value) {
                    if (!isset($old[$name]) || !$old[$name] && $value) {
                        $old[$name] = $value;
                    }
                }

                return $old;
            }
        "},
    }

    test_analysis! {
        name = negated_isset_narrows_parent_array_type,
        code = indoc! {"
            <?php

            /**
             * @return array{foo?: array{bar?: string}}
             */
            function y(): array { return []; }

            $y = y();

            if (isset($y['foo']) && !isset($y['foo']['bar'])) {
                echo $y['foo']['bar'];
                echo $y['foo']['baz'];
            }
        "},
        issues = [
            IssueCode::UndefinedStringArrayIndex,  // $y['foo']['bar']
            IssueCode::UndefinedStringArrayIndex,  // $y['foo']['baz']
        ],
    }

    test_analysis! {
        name = variable_key_narrowing_not_null,
        code = indoc! {"
            <?php

            /**
             * @param array<string, int|null> $map
             */
            function testNotNullVariableKeyNarrowing(array $map, string $key): int
            {
                if ($map[$key] !== null) {
                    return $map[$key];
                }

                return 0;
            }
        "},
    }
}
