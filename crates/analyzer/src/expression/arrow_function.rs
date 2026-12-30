use foldhash::HashSet;
use std::rc::Rc;

use mago_allocator::Arena;
use mago_bytes::BytesDisplay;
use mago_codex::context::ScopeContext;
use mago_span::HasSpan;
use mago_syntax::cst::ArrowFunction;
use mago_syntax::cst::Node;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::utils::inherit_too_wide_thrown_exceptions;
use crate::error::AnalysisError;
use crate::statement::attributes::AttributeTarget;
use crate::statement::attributes::analyze_attributes;
use crate::statement::function_like::FunctionLikeBody;
use crate::statement::function_like::analyze_function_like;
use crate::statement::function_like::resolve_closure_like_type;
use crate::statement::function_like::unused_parameter;
use crate::utils::expression::variable::get_variables_referenced_in_expression;
use crate::utils::expression::variable::get_variables_with_mutated_objects;
use crate::utils::expression::variable::is_readonly_property_chain;
use crate::utils::missing_type_hints;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for ArrowFunction<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_attributes(
            context,
            block_context,
            artifacts,
            self.attribute_lists.as_slice(),
            AttributeTarget::Function,
        )?;

        let s = self.span();

        let Some(function_metadata) = context.codebase.get_closure_at(context.source_file, s) else {
            return Err(AnalysisError::InternalError(
                format!(
                    "Metadata for arrow function defined in `{}` at offset {} not found.",
                    BytesDisplay(&context.source_file.name),
                    s.start.offset
                ),
                s,
            ));
        };

        let mut scope = ScopeContext::new(block_context.scope.get_reference_origin());
        scope.set_function_like(Some(function_metadata));
        if let Some(bind_scope) = &artifacts.closure_bind_scope {
            if let Some(class_name) = bind_scope.class_name {
                scope.set_class_like(context.codebase.get_class_like(class_name.as_bytes()));
            } else {
                scope.set_class_like(block_context.scope.get_class_like());
            }

            scope.set_static(self.r#static.is_some() || !bind_scope.has_this);
        } else {
            scope.set_class_like(block_context.scope.get_class_like());
            scope.set_static(self.r#static.is_some() || block_context.scope.is_static());
        }

        let mut inner_block_context = BlockContext::new(scope, context.settings.register_super_globals);
        inner_block_context.known_functions.clone_from(&block_context.known_functions);
        inner_block_context.known_constants.clone_from(&block_context.known_constants);
        inner_block_context.flags.set_has_extracted_variables(block_context.flags.has_extracted_variables());

        if !inner_block_context.scope.is_static()
            && artifacts.closure_bind_scope.as_ref().is_none_or(|bind_scope| bind_scope.class_name.is_none())
            && let Some(this_type) = block_context.locals.get(&word(b"$this"))
        {
            inner_block_context.locals.insert(word(b"$this"), Rc::clone(this_type));
        }

        let variables = get_variables_referenced_in_expression(self.expression, true);
        let params = self.parameter_list.parameters.iter().map(|param| param.variable.name).collect::<HashSet<_>>();

        let (mutated_objects, writes_static_property) =
            get_variables_with_mutated_objects(Node::Expression(self.expression));
        block_context.closure_writes_static_properties |= writes_static_property;
        if self.r#static.is_none() && mutated_objects.contains(b"$this".as_slice()) {
            block_context.closure_captured_variables.insert(word(b"$this"));
        }

        let captured = variables
            .iter()
            .map(|(variable, _)| *variable)
            .filter(|variable| *variable != b"$this" && !params.contains(variable))
            .collect::<HashSet<_>>();

        for (variable_id, variable_type) in &block_context.locals {
            let bytes = variable_id.as_bytes();
            if let Some(bracket) = memchr::memchr(b'[', bytes)
                && captured.contains(&bytes[..bracket])
                && memchr::memmem::find(bytes, b"->").is_none()
                && offset_keys_are_captured(&bytes[bracket..], &captured)
            {
                inner_block_context.locals.insert(*variable_id, Rc::clone(variable_type));
            }
        }

        for (variable, _) in variables {
            if variable == b"$this" || params.contains(&variable) {
                continue;
            }

            let variable_atom = word(variable);

            if inner_block_context.variables_possibly_in_scope.contains(&variable_atom) {
                continue;
            }

            block_context.add_conditionally_referenced_variable(variable);
            if mutated_objects.contains(variable) {
                block_context.closure_captured_variables.insert(variable_atom);
            }

            if let Some(existing_type) = block_context.locals.get(&variable_atom).cloned() {
                inner_block_context.locals.insert(variable_atom, existing_type);

                if block_context.possibly_undefined_variable_ids.contains(&variable_atom) {
                    inner_block_context.possibly_undefined_variable_ids.insert(variable_atom);
                }
            }

            inner_block_context.variables_possibly_in_scope.insert(variable_atom);
        }

        for (variable_id, variable_type) in &block_context.locals {
            if variable_id.as_bytes().windows(2).any(|window| window == b"->")
                && is_readonly_property_chain(context.codebase, &block_context.locals, variable_id.as_bytes())
            {
                inner_block_context.locals.insert(*variable_id, Rc::clone(variable_type));
            }
        }

        if !context.settings.allow_implicit_pipe_callable_types || !block_context.is_in_pipe_callable(self.span()) {
            for parameter in &self.parameter_list.parameters {
                missing_type_hints::check_parameter_type_hint(
                    context,
                    block_context.scope.get_class_like(),
                    function_metadata,
                    parameter,
                );
            }

            missing_type_hints::check_return_type_hint(
                context,
                block_context.scope.get_class_like(),
                function_metadata,
                b"arrow function",
                self.return_type_hint.as_ref(),
                self.span(),
            );
        }

        // Check for imprecise type hints (bare `array` or `iterable`)
        for (i, parameter) in self.parameter_list.parameters.iter().enumerate() {
            missing_type_hints::check_imprecise_parameter_type_hint(context, function_metadata, parameter, i);
        }

        missing_type_hints::check_imprecise_return_type_hint(
            context,
            function_metadata,
            b"arrow function",
            self.return_type_hint.as_ref(),
        );

        let (inferred_parameter_types, inferred_return_type) =
            match artifacts.closure_signature_hints.remove(&self.span()) {
                Some((parameter_types, return_type)) => (Some(parameter_types), return_type),
                None => (artifacts.inferred_parameter_types.take(), artifacts.inferred_return_type.take()),
            };
        let inner_artifacts = analyze_function_like(
            context,
            artifacts,
            &mut inner_block_context,
            function_metadata,
            &self.parameter_list,
            FunctionLikeBody::Expression(self.expression),
            inferred_parameter_types,
            inferred_return_type,
        )?;

        if block_context.flags.inside_call() {
            inherit_too_wide_thrown_exceptions(context, block_context, &inner_block_context);
        }

        let resulting_closure = resolve_closure_like_type(
            context,
            s,
            function_metadata,
            &inner_block_context.scope,
            inner_block_context.flags.has_returned(),
            inner_artifacts,
            false,
        );

        artifacts.set_expression_type(self, resulting_closure);

        if context.settings.find_unused_parameters {
            unused_parameter::check_unused_params(
                function_metadata,
                self.parameter_list.parameters.as_slice(),
                FunctionLikeBody::Expression(self.expression),
                context,
            );
        }

        Ok(())
    }
}

/// Whether every variable an offset path reads as a key, as in `[$k]`, is captured too.
fn offset_keys_are_captured(path: &[u8], captured: &HashSet<&[u8]>) -> bool {
    memchr::memmem::find_iter(path, b"[$").all(|start| {
        let name = &path[start + 1..];
        let end = name[1..]
            .iter()
            .position(|byte| !(byte.is_ascii_alphanumeric() || *byte == b'_'))
            .map_or(name.len(), |length| length + 1);

        captured.contains(&name[..end])
    })
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::test_analysis;

    test_analysis! {
        name = concat_operator_test,
        code = indoc! {"
            <?php

            function i_take_float(float $_f): void {}
            function i_take_string(string $_s): void {}

            /**
             * @template T
             * @template U
             *
             * @param list<T> $list
             * @param (Closure(T): U) $callback
             *
             * @return list<U>
             */
            function map_vector(array $list, Closure $callback): array
            {
                $result = [];
                foreach ($list as $item) {
                    $result[] = $callback($item);
                }

                return $result;
            }

            $integers = [1, 2, 3];
            $strings = map_vector($integers, fn(int $i): string => (string) $i);
            $floats = map_vector($integers, fn(int $i): float => (float) $i);

            foreach ($strings as $s) {
                i_take_string($s);
            }

            foreach ($floats as $f) {
                i_take_float($f);
            }
        "}
    }

    test_analysis! {
        name = returns_typed_closure_arrow,
        code = indoc! {"
            <?php

            /**
             * @param (Closure(int): int) $f
             * @param (Closure(int): int) $g
             *
             * @return (Closure(int): int)
             */
            function foo(Closure $f, Closure $g): Closure {
                return fn(int $x): int => $f($g($x));
            }
        "}
    }

    test_analysis! {
        name = inferred_arrow_function_return_type,
        code = indoc! {"
            <?php

            /**
             * @param (Closure(): 'Hello, World!') $fn
             */
            function x(Closure $fn)
            {
                echo $fn();
            }

            x(fn(): string => 'Hello, World!');
            x(fn() => 'Hello, World!');
        "}
    }

    test_analysis! {
        name = arrow_function_returns_never,
        code = indoc! {"
            <?php

            function i_never_return(): never {
                while (true) {
                    // Infinite loop
                }
            }

            /**
             * @param (Closure(): never) $task
             * @return never
             */
            function run(Closure $task): never {
                $task();
            }

            run(fn(): never => i_never_return());
        "}
    }

    test_analysis! {
        name = arrow_function_templates,
        code = indoc! {"
            <?php

            function i_take_int(int $_i): void {}
            function i_take_float(float $_f): void {}
            function i_take_string(string $_s): void {}

            /**
             * @template T
             * @template U
             *
             * @param list<T> $list
             * @param (Closure(T): U) $callback
             *
             * @return list<U>
             */
            function map_vector(array $list, Closure $callback): array {
                $result = [];
                foreach ($list as $item) {
                    $result[] = $callback($item);
                }
                return $result;
            }

            /**
             * @template T
             * @template U
             *
             * @param T $item
             * @param (Closure(T): U) $callback
             *
             * @return array{'before': T, 'after': U}
             */
            function cap(mixed $item, Closure $callback): array {
                return ['before' => $item, 'after' => $callback($item)];
            }

            $mapper =
                /**
                 * @template T
                 * @template U
                 *
                 * @param list<T> $list
                 * @param (Closure(T): U) $callback
                 *
                 * @return list<array{'before': T, 'after': U}>
                 */
                fn(array $list, Closure $callback): array => map_vector(
                    $list,
                    /**
                     * @param T $item
                     * @return array{'before': T, 'after': U}
                     */
                    fn($item) => cap($item, $callback),
                );

            $integers = [1, 2, 3];
            foreach ($mapper($integers, fn(int $i): float => (float) $i) as $item) {
                i_take_int($item['before']);
                i_take_float($item['after']);
            }

            foreach ($mapper($integers, fn(int $i): string => (string) $i) as $item) {
                i_take_int($item['before']);
                i_take_string($item['after']);
            }
        "}
    }
}
