use std::rc::Rc;
use std::sync::Arc;

use mago_allocator::Arena;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::is_certain_item;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::Call;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Foreach;
use mago_syntax::cst::ForeachTarget;
use mago_syntax::cst::Statement;
use mago_syntax::cst::UnaryPostfix;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::concat_word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::BreakContext;
use crate::context::scope::control_action::ControlAction;
use crate::context::scope::loop_scope::LoopScope;
use crate::context::scope::var_has_root;
use crate::context::scope::var_references_dynamic;
use crate::error::AnalysisError;
use crate::expression::assignment::PropertyWriteKind;
use crate::expression::assignment::analyze_assignment_target;
use crate::expression::assignment::assign_to_expression;
use crate::invocation::post_process::refresh_array_root_type;
use crate::statement::r#loop;
use crate::statement::r#loop::assignment_map_visitor::get_assignment_map;
use crate::utils::expression::get_block_expression_id;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Foreach<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let iterator = self.expression;
        let is_by_reference = match &self.target {
            ForeachTarget::Value(v) => v.value.is_reference(),
            ForeachTarget::KeyValue(kv) => kv.value.is_reference(),
        };

        let iterator_variable_id = get_block_expression_id(iterator, context, block_context);

        let (always_enters_loop, mut key_type, mut value_type) =
            r#loop::analyze_iterator(context, block_context, artifacts, iterator, iterator_variable_id, self)?;

        if !context.settings.analyze_dead_code
            && artifacts.get_expression_type(iterator).is_some_and(TUnion::is_empty_array)
        {
            return Ok(());
        }

        if !context.settings.analyze_dead_code
            && (key_type.is_never() || value_type.is_never())
            && artifacts.get_expression_type(iterator).is_some_and(|iterator_type| {
                iterator_type
                    .types
                    .iter()
                    .all(|atomic| atomic.is_array() || atomic.is_iterable() || atomic.is_traversable(context.codebase))
            })
        {
            return Ok(());
        }

        if key_type.is_never() {
            key_type = get_mixed();
        }

        if value_type.is_never() {
            value_type = get_mixed();
        }

        let value_expression = match self.target.value() {
            Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Reference(_), operand }) => operand,
            value => value,
        };

        let value_expression_id = get_block_expression_id(value_expression, context, block_context);
        if let (Expression::Variable(Variable::Direct(_)), Some(value_expression_id)) =
            (value_expression, value_expression_id)
        {
            block_context.remove_access_paths_of(value_expression_id);
        }

        let mut loop_block_context = block_context.clone();
        loop_block_context.flags.set_inside_loop(true);
        loop_block_context.break_types.push(BreakContext::Loop(self.span()));

        value_type.set_by_reference(is_by_reference);

        if is_by_reference && let Expression::Variable(Variable::Direct(direct_variable)) = value_expression {
            loop_block_context.detach_reference(Word::from(direct_variable.name));
            loop_block_context.references_to_external_scope.remove(&Word::from(direct_variable.name));
            loop_block_context.references_possibly_from_confusing_scope.remove(&Word::from(direct_variable.name));
        }

        let source_value_type = value_type.clone();
        let property_item_type = (is_by_reference && reaches_property(iterator)).then(|| source_value_type.clone());
        let restored_key_variables =
            widen_destructuring_keys_changed_by_loop(value_expression, self.body.statements(), &mut loop_block_context);
        analyze_assignment_target(value_expression, context, &mut loop_block_context, artifacts)?;
        let assigned = assign_to_expression(
            context,
            &mut loop_block_context,
            artifacts,
            value_expression,
            value_expression_id,
            None,
            Rc::new(value_type),
            false,
            if is_by_reference { PropertyWriteKind::Mutation } else { PropertyWriteKind::Direct },
        )?;
        loop_block_context.locals.extend(restored_key_variables);

        if !assigned {
            context.collector.report_with_code(
                IssueCode::InvalidForeachValue,
                Issue::error("The value expression in `foreach` is not assignable.")
                    .with_annotation(
                        Annotation::primary(value_expression.span())
                            .with_message("This expression cannot be assigned to"),
                    )
                    .with_note("The value expression must be writable.")
                    .with_help(
                        "Ensure the value expression is a valid variable, array, or an object property. If using a complex expression, consider assigning it to a variable first.",
                    ),
            );
        }

        let mut key_expression_id = None;
        if let Some(key_expression) = self.target.key() {
            key_expression_id = get_block_expression_id(key_expression, context, block_context);

            analyze_assignment_target(key_expression, context, &mut loop_block_context, artifacts)?;
            let assigned = assign_to_expression(
                context,
                &mut loop_block_context,
                artifacts,
                key_expression,
                key_expression_id,
                None,
                Rc::new(key_type),
                false,
                PropertyWriteKind::Direct,
            )?;

            if !assigned {
                context.collector.report_with_code(
                    IssueCode::InvalidForeachKey,
                    Issue::error("The key expression in `foreach` is not assignable.")
                        .with_annotation(
                            Annotation::primary(key_expression.span())
                                .with_message("This expression cannot be assigned to"),
                        )
                        .with_note("The key expression must be writable.")
                        .with_help(
                            "Ensure the key expression is a valid variable, array, or an object property. If using a complex expression, consider assigning it to a variable first.",
                        ),
                );
            }
        }

        if visits_every_value(iterator, artifacts.get_expression_type(iterator)) {
            loop_block_context.foreach_variables.extend(value_expression_id.into_iter().chain(key_expression_id));
        }

        if is_by_reference && let Expression::Variable(Variable::Direct(direct_variable)) = value_expression {
            loop_block_context.references_to_external_scope.insert(Word::from(direct_variable.name));
        }

        let foreach_entry = if !is_by_reference
            && matches!(iterator, Expression::Variable(Variable::Direct(_)))
            && artifacts.get_expression_type(iterator).is_some_and(|ty| ty.types.iter().all(TAtomic::is_array))
            && self.target.key().is_some_and(|key| matches!(key, Expression::Variable(Variable::Direct(_))))
            && matches!(value_expression, Expression::Variable(Variable::Direct(_)))
            && let (Some(iterator_id), Some(key_id), Some(value_id)) =
                (iterator_variable_id, key_expression_id, value_expression_id)
        {
            let entry_id = concat_word!(iterator_id.as_bytes(), b"[", key_id.as_bytes(), b"]");
            loop_block_context.locals.insert(entry_id, Rc::new(source_value_type.clone()));
            loop_block_context.derived_local_sources.insert(value_id, entry_id);

            Some((iterator_id, key_id, value_id, entry_id, Rc::new(source_value_type)))
        } else {
            None
        };

        let iterates_property = reaches_property(iterator);
        let iterates_item = matches!(iterator, Expression::ArrayAccess(access)
            if artifacts.get_expression_type(access.array).is_some_and(|array_type| !array_type.has_object_type()));
        let reference_entry = if is_by_reference
            && (iterates_property || iterates_item || matches!(iterator, Expression::Variable(Variable::Direct(_))))
            && matches!(value_expression, Expression::Variable(Variable::Direct(_)))
        {
            iterator_variable_id.zip(value_expression_id)
        } else {
            None
        };

        let mut loop_scope = LoopScope::new(self.span(), block_context.locals.clone(), None);
        loop_scope.header_assigned_variables.extend(value_expression_id.into_iter().chain(key_expression_id));
        loop_block_context.possibly_assigned_variable_ids.extend(loop_scope.header_assigned_variables.iter().copied());
        if let Some((_, _, _, entry_id, entry_type)) = &foreach_entry {
            loop_scope.parent_context_variables.insert(*entry_id, Rc::clone(entry_type));
            loop_scope.tracks_assignment_targets = true;
        }

        if reference_entry.is_some() {
            loop_scope.tracks_assignment_targets = true;
        }

        let (inner_loop_block_context, loop_scope) = r#loop::analyze(
            context,
            self.body.statements(),
            &[],
            vec![],
            loop_scope,
            &mut loop_block_context,
            block_context,
            artifacts,
            false,
            always_enters_loop,
        )?;

        let refined_entry = if let Some((iterator_id, key_id, value_id, entry_id, original_entry_type)) = foreach_entry
            && !loop_scope.final_actions.contains(ControlAction::Break)
            && assignments_only_target_current_entry(
                iterator_id,
                key_id,
                value_id,
                entry_id,
                &loop_scope.assignment_targets,
            )
            && let Some(entry_type) = inner_loop_block_context.locals.get(&entry_id)
            && entry_type != &original_entry_type
            && !entry_type.is_mixed()
        {
            Some((iterator_id, Rc::clone(entry_type)))
        } else {
            None
        };

        let refined_entry = refined_entry.or_else(|| {
            let (iterator_id, value_id) = reference_entry?;
            if loop_scope.assignment_targets.iter().any(|target| {
                var_has_root(*target, iterator_id)
                    || var_has_root(iterator_id, *target)
                    || var_references_dynamic(iterator_id, *target)
            }) {
                return None;
            }

            let value_type = inner_loop_block_context.locals.get(&value_id)?;

            let mut value_type = (**value_type).clone();
            value_type.set_by_reference(false);

            // An item a `break` or `continue` skips keeps its old type.
            if loop_scope.final_actions.contains(ControlAction::Break)
                || loop_scope.final_actions.contains(ControlAction::Continue)
            {
                let iterator_type = artifacts.get_expression_type(iterator)?;
                let [TAtomic::Array(array)] = iterator_type.types.as_ref() else {
                    return None;
                };

                value_type = combine_union_types(
                    &value_type,
                    &get_array_parameters(array, context.codebase).1,
                    context.codebase,
                    context.settings.combiner_options(),
                );
            }

            Some((iterator_id, Rc::new(value_type)))
        });

        r#loop::inherit_loop_block_context(
            context,
            block_context,
            loop_block_context,
            inner_loop_block_context,
            loop_scope,
            always_enters_loop,
            /* infinite_loop = */ false,
        );

        // Refine after inheriting the loop context so a non-empty iterator's
        // widened type does not overwrite the fully transformed value type.
        if let Some((iterator_id, entry_type)) = refined_entry
            && let Some(iterator_type) =
                block_context.locals.get(&iterator_id).or_else(|| artifacts.get_rc_expression_type(iterator))
            && let Some(refined) = refine_foreach_array_values(iterator_type, &entry_type)
        {
            if let Some(property_item_type) = property_item_type {
                let keeps_item_type =
                    union_comparator::is_contained(context.codebase, &entry_type, &property_item_type);

                if !keeps_item_type {
                    assign_to_expression(
                        context,
                        block_context,
                        artifacts,
                        iterator,
                        Some(iterator_id),
                        None,
                        Rc::new(refined),
                        false,
                        PropertyWriteKind::Mutation,
                    )?;
                }
            } else {
                let refined = Rc::new(refined);
                if is_by_reference {
                    let iterator_type = Rc::clone(iterator_type);
                    block_context.remove_descendants(context, iterator_id, &iterator_type, Some(&refined));
                }

                if matches!(iterator, Expression::Variable(_)) {
                    block_context.locals.insert(iterator_id, refined);
                } else {
                    refresh_array_root_type(context, block_context, artifacts, iterator);
                    assign_to_expression(
                        context,
                        block_context,
                        artifacts,
                        iterator,
                        Some(iterator_id),
                        None,
                        refined,
                        false,
                        PropertyWriteKind::Mutation,
                    )?;
                }
            }
        }

        Ok(())
    }
}

/// Whether the loop visits every key and value its variables can hold: a sealed array whose entries are all set,
/// or the `cases()` of an enum. Writes keyed by such a variable then set every key once the loop is done.
fn visits_every_value(iterator: &Expression<'_>, iterator_type: Option<&TUnion>) -> bool {
    let Some([TAtomic::Array(array)]) = iterator_type.map(|iterator_type| iterator_type.types.as_ref()) else {
        return false;
    };

    match array {
        TArray::List(list) if list.element_type.is_never() => {
            list.known_elements.as_deref().is_some_and(|elements| elements.values().all(is_certain_item))
        }
        TArray::Keyed(keyed) if keyed.parameters.is_none() => {
            keyed.known_items.as_deref().is_some_and(|items| items.values().all(is_certain_item))
        }
        TArray::List(list) => {
            matches!(iterator, Expression::Call(Call::StaticMethod(call))
                if matches!(&call.method, ClassLikeMemberSelector::Identifier(method) if method.value.eq_ignore_ascii_case(b"cases")))
                && list.element_type.types.iter().all(|atomic| matches!(atomic, TAtomic::Object(TObject::Enum(_))))
        }
        TArray::Keyed(_) => false,
    }
}

fn reaches_property(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Parenthesized(parenthesized) => reaches_property(parenthesized.expression),
        Expression::Access(Access::Property(_) | Access::StaticProperty(_)) => true,
        Expression::ArrayAccess(array_access) => reaches_property(array_access.array),
        _ => false,
    }
}

fn assignments_only_target_current_entry(
    iterator_id: Word,
    key_id: Word,
    value_id: Word,
    entry_id: Word,
    assignment_targets: &mago_word::WordSet,
) -> bool {
    for variable_id in assignment_targets {
        if *variable_id == key_id
            || *variable_id == value_id
            || (!var_has_root(*variable_id, entry_id) && var_has_root(*variable_id, iterator_id))
        {
            return false;
        }
    }

    true
}

fn refine_foreach_array_values(array_type: &TUnion, value_type: &TUnion) -> Option<TUnion> {
    let mut refined = array_type.clone();

    for atomic in refined.types.to_mut() {
        let TAtomic::Array(array) = atomic else {
            return None;
        };

        if array.is_empty() {
            continue;
        }

        match array {
            TArray::List(list) => {
                if !list.element_type.is_never() {
                    list.element_type = Arc::new(value_type.clone());
                }

                if let Some(known_elements) = list.known_elements.as_mut().map(Arc::make_mut) {
                    for (_, element_type) in known_elements.values_mut() {
                        *element_type = value_type.clone();
                    }
                }
            }
            TArray::Keyed(keyed) => {
                if let Some(known_items) = keyed.known_items.as_mut() {
                    for (_, item_type) in Arc::make_mut(known_items).values_mut() {
                        *item_type = value_type.clone();
                    }
                }

                if let Some((key_type, _)) = keyed.parameters.as_ref() {
                    keyed.parameters = Some((Arc::clone(key_type), Arc::new(value_type.clone())));
                } else if keyed.known_items.is_none() {
                    keyed.parameters = Some((Arc::new(get_arraykey()), Arc::new(value_type.clone())));
                }
            }
        }
    }

    Some(refined)
}

/// A destructuring key is evaluated on every iteration: a key variable the body reassigns, or one the key itself
/// increments, can hold other values than on entry. Such variables get their general type for the destructuring;
/// the returned ones are given back their entry type afterwards.
fn widen_destructuring_keys_changed_by_loop(
    target: &Expression<'_>,
    statements: &[Statement<'_>],
    block_context: &mut BlockContext<'_>,
) -> Vec<(Word, Rc<TUnion>)> {
    let mut keys = Vec::new();
    collect_destructuring_keys(target, &mut keys);
    if keys.is_empty() {
        return Vec::new();
    }

    let (assigned_in_body, _, _) = get_assignment_map(&[], &[], statements);
    let mut restored = Vec::new();
    for key in keys {
        let (variable, changed_by_key) = match key.unparenthesized() {
            Expression::Variable(Variable::Direct(variable)) => (variable, false),
            Expression::UnaryPostfix(UnaryPostfix { operand, .. })
            | Expression::UnaryPrefix(UnaryPrefix { operand, .. }) => {
                let Expression::Variable(Variable::Direct(variable)) = operand.unparenthesized() else {
                    continue;
                };

                (variable, true)
            }
            _ => continue,
        };

        let variable_id = Word::from(variable.name);
        if !changed_by_key && !assigned_in_body.contains_key(&variable_id) {
            continue;
        }

        let Some(entry_type) = block_context.locals.get(&variable_id).cloned() else {
            continue;
        };

        let mut widened = (*entry_type).clone();
        widened.widen_literals();
        block_context.locals.insert(variable_id, Rc::new(widened));
        if !changed_by_key {
            restored.push((variable_id, entry_type));
        }
    }

    restored
}

fn collect_destructuring_keys<'ast, 'arena>(
    target: &'ast Expression<'arena>,
    keys: &mut Vec<&'ast Expression<'arena>>,
) {
    let elements = match target.unparenthesized() {
        Expression::Array(array) => &array.elements,
        Expression::List(list) => &list.elements,
        _ => return,
    };

    for element in elements.iter() {
        if let ArrayElement::KeyValue(element) = element
            && !matches!(element.key.unparenthesized(), Expression::Literal(_))
        {
            keys.push(element.key);
        }

        if let Some(value) = element.get_value() {
            collect_destructuring_keys(value, keys);
        }
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = foreach_basic,
        code = indoc! {"
            <?php

            namespace X;

            /**
             * @template T of int|float
             *
             * @param list<T> $numbers
             *
             * @return ($numbers is non-empty-list<T> ? T : null)
             *
             * @pure
             */
            function min(array $numbers): null|float|int
            {
                $min = null;
                foreach ($numbers as $number) {
                    if (null === $min || $number < $min) {
                        $min = $number;
                    }
                }

                return $min;
            }

            /**
             * @template T
             *
             * @param iterable<T> $numbers
             * @param (callable(T): numeric) $numeric_function
             *
             * @return T|null
             */
            function min_by(iterable $numbers, callable $numeric_function): mixed
            {
                $min = null;
                $min_num = null;
                foreach ($numbers as $value) {
                    $value_num = $numeric_function($value);
                    if (null === $min_num || $value_num <= $min_num) {
                        $min = $value;
                        $min_num = $value_num;
                    }
                }

                return $min;
            }

            /**
             * @template T of int|float
             *
             * @param T $first
             * @param T $second
             * @param T ...$rest
             *
             * @return T
             *
             * @pure
             */
            function minva(int|float $first, int|float $second, int|float ...$rest): int|float
            {
                $min = $first < $second ? $first : $second;
                foreach ($rest as $number) {
                    if ($number < $min) {
                        $min = $number;
                    }
                }

                return $min;
            }

            /**
             * @template T of int|float
             *
             * @param list<T> $numbers
             *
             * @return ($numbers is non-empty-list<T> ? T : null)
             *
             * @pure
             */
            function max(array $numbers): null|int|float
            {
                $max = null;
                foreach ($numbers as $number) {
                    if (null === $max || $number > $max) {
                        $max = $number;
                    }
                }

                return $max;
            }

            /**
             * @template T
             *
             * @param iterable<T> $numbers
             * @param (callable(T): numeric) $numeric_function
             *
             * @return T|null
             */
            function max_by(iterable $numbers, callable $numeric_function): mixed
            {
                $max = null;
                $max_num = null;
                foreach ($numbers as $value) {
                    $value_num = $numeric_function($value);
                    if (null === $max_num || $value_num >= $max_num) {
                        $max = $value;
                        $max_num = $value_num;
                    }
                }

                return $max;
            }

            /**
             * @template T of int|float
             *
             * @param T $first
             * @param T $second
             * @param T ...$rest
             *
             * @return T
             *
             * @pure
             */
            function maxva(int|float $first, int|float $second, int|float ...$rest): int|float
            {
                $max = $first > $second ? $first : $second;
                foreach ($rest as $number) {
                    if ($number > $max) {
                        $max = $number;
                    }
                }

                return $max;
            }
        "}
    }

    test_analysis! {
        name = iterating_over_intersection,
        code = indoc! {r#"
            <?php

            /**
             * @template K
             * @template-covariant V
             */
            interface Traversable
            {
            }

            /**
             * @template K
             * @template-covariant V
             *
             * @extends Traversable<K, V>
             */
            interface IteratorAggregate extends Traversable
            {
                /**
                 * @return Traversable<K, V>
                 */
                public function getIterator(): Traversable;
            }

            class X
            {
            }

            /**
             * @implements IteratorAggregate<int, string>
             */
            class Y extends X implements IteratorAggregate
            {
                /**
                 * @return Traversable<int, string>
                 */
                public function getIterator(): Traversable
                {
                    return $this->getIterator();
                }
            }

            /**
             * @return X&Traversable<int, string>
             */
            function y(): X
            {
                return new Y();
            }

            foreach (y() as $item) {
                echo $item . "\n";
            }
        "#},
        issues = [
            // Traversable: K and V not used in interface body
            IssueCode::UnusedTemplateParameter,
            IssueCode::UnusedTemplateParameter,
        ]
    }
}
