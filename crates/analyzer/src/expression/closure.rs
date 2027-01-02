use std::rc::Rc;
use std::sync::Arc;

use foldhash::HashMap;

use mago_allocator::Arena;
use mago_bytes::BytesDisplay;
use mago_codex::context::ScopeContext;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_null;
use mago_codex::ttype::union::TUnion;
use mago_database::file::File;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Closure;
use mago_syntax::cst::ClosureUseClause;
use mago_syntax::cst::Node;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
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
use crate::utils::expression::variable::get_variables_with_mutated_objects;
use crate::utils::expression::variable::is_readonly_property_chain;
use crate::utils::expression::variable::may_write_variable;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Closure<'arena> {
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
                    "Metadata for closure defined in `{}` at offset {} not found.",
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

        if !inner_block_context.scope.is_static()
            && artifacts.closure_bind_scope.as_ref().is_none_or(|bind_scope| bind_scope.class_name.is_none())
            && let Some(this_type) = block_context.locals.get(&word(b"$this"))
        {
            inner_block_context.locals.insert(word(b"$this"), Rc::clone(this_type));
        }

        if !inner_block_context.scope.is_static() {
            for (variable_id, variable_type) in &block_context.locals {
                if variable_id.as_bytes().starts_with(b"$this->")
                    && is_readonly_property_chain(context.codebase, &block_context.locals, variable_id.as_bytes())
                {
                    inner_block_context.locals.insert(*variable_id, Rc::clone(variable_type));
                }
            }
        }

        let (mutated_objects, writes_static_property) = get_variables_with_mutated_objects(Node::Block(&self.body));
        block_context.closure_writes_static_properties |= writes_static_property;
        if self.r#static.is_none() && mutated_objects.contains(b"$this".as_slice()) {
            block_context.closure_captured_variables.insert(word(b"$this"));
        }

        let mut variable_spans = HashMap::default();
        if let Some(use_clause) = self.use_clause.as_ref() {
            for use_variable in &use_clause.variables {
                let variable_bytes = use_variable.variable.name;
                let variable = BytesDisplay(variable_bytes);
                let is_by_reference = use_variable.ampersand.is_some();

                // has_variable() has side effects, so use contains_key() directly.
                if !is_by_reference || block_context.locals.contains_key(&word(variable_bytes)) {
                    let was_inside_general_use = block_context.flags.inside_general_use();
                    let was_inside_variable_reference = block_context.flags.inside_variable_reference();
                    block_context.flags.set_inside_general_use(true);
                    block_context.flags.set_inside_variable_reference(is_by_reference);
                    use_variable.variable.analyze(context, block_context, artifacts)?;
                    block_context.flags.set_inside_general_use(was_inside_general_use);
                    block_context.flags.set_inside_variable_reference(was_inside_variable_reference);
                }

                if mutated_objects.contains(variable_bytes) {
                    block_context.closure_captured_variables.insert(word(variable_bytes));
                }

                let variable_span = use_variable.variable.span;

                if let Some(previous_span) = variable_spans.get(&variable_bytes) {
                    context.collector.report_with_code(
                        IssueCode::DuplicateClosureUseVariable,
                        Issue::error(format!("Variable `{variable}` is imported multiple times into the closure.",))
                            .with_annotation(
                                Annotation::primary(variable_span)
                                    .with_message(format!("Duplicate import of `{variable}`")),
                            )
                            .with_annotation(
                                Annotation::secondary(*previous_span)
                                    .with_message(format!("Variable `{variable}` was already imported here")),
                            )
                            .with_note(
                                "A variable can only be imported into a closure's scope once via the `use` clause.",
                            )
                            .with_help(format!("Remove the redundant import of `{variable}`.")),
                    );
                }

                if !is_by_reference
                    && !block_context.has_variable(variable_bytes)
                    && !block_context.flags.has_extracted_variables()
                    && !block_context.flags.may_have_included_variables()
                {
                    context.collector.report_with_code(
                        IssueCode::UndefinedVariableInClosureUse,
                        Issue::error(format!(
                            "Cannot import undefined variable `{variable}` into closure.",
                        ))
                        .with_annotation(
                            Annotation::primary(use_variable.variable.span)
                                .with_message(format!("Variable `{variable}` is not defined in the parent scope")),
                        )
                        .with_note(
                            "Only variables that exist in the scope where the closure is defined can be captured using the `use` keyword."
                        )
                        .with_help(format!(
                            "Ensure `{variable}` is defined and assigned a value in the parent scope before the closure definition, or remove it from the `use` clause.",
                        )),
                    );
                }

                variable_spans.insert(variable_bytes, variable_span);

                let variable_atom = word(variable_bytes);
                let mut variable_type =
                    block_context.locals.get(&variable_atom).cloned().unwrap_or_else(|| Rc::new(get_mixed()));

                if is_by_reference {
                    if let Some(created_type) = block_context.create_referenced_variable(variable_atom) {
                        variable_type = created_type;
                    }
                } else if variable_type.possibly_undefined() || variable_type.possibly_undefined_from_try() {
                    let mut captured = add_union_type(
                        (*variable_type).clone(),
                        &get_null(),
                        context.codebase,
                        CombinerOptions::default(),
                    );
                    captured.set_possibly_undefined(false, Some(false));
                    variable_type = Rc::new(captured);
                }

                if is_by_reference {
                    let captures_itself = is_closure_itself(&variable_type, context.source_file, s);

                    Rc::make_mut(&mut variable_type).set_by_reference(true);
                    if may_write_variable(&self.body, variable_bytes) {
                        inner_block_context.references_to_external_scope.insert(variable_atom);
                    }

                    // Writes from one call are visible in the next call, the same as for a
                    // `static` local, so the capture takes part in static local inference.
                    // Its type is widened after that inference, see `add_captured_types`.
                    // A closure that captures itself for recursion keeps its own type.
                    if !captures_itself {
                        inner_block_context.static_locals.insert(variable_atom);
                    }
                }

                inner_block_context.locals.insert(variable_atom, Rc::clone(&variable_type));
                inner_block_context.variables_possibly_in_scope.insert(variable_atom);

                for (variable_id, variable_type) in &block_context.locals {
                    let Some(stripped_variable_id) = variable_id.as_bytes().strip_prefix(variable_bytes) else {
                        continue;
                    };

                    if !offsets_are_captured(stripped_variable_id, use_clause) {
                        continue;
                    }

                    if stripped_variable_id.starts_with(b"[")
                        || (stripped_variable_id.starts_with(b"-")
                            && is_readonly_property_chain(
                                context.codebase,
                                &block_context.locals,
                                variable_id.as_bytes(),
                            ))
                    {
                        let mut imported_type = Rc::clone(variable_type);
                        if is_by_reference {
                            let inner_descendant = Rc::make_mut(&mut imported_type);
                            inner_descendant.set_by_reference(true);
                            widen_by_reference_type(inner_descendant);
                        }

                        inner_block_context.locals.insert(*variable_id, imported_type);
                        inner_block_context.variables_possibly_in_scope.insert(*variable_id);
                    }
                }
            }
        }

        if !context.settings.allow_implicit_pipe_callable_types || !block_context.is_in_pipe_callable(self.span()) {
            for parameter in &self.parameter_list.parameters {
                crate::utils::missing_type_hints::check_parameter_type_hint(
                    context,
                    block_context.scope.get_class_like(),
                    function_metadata,
                    parameter,
                );
            }

            crate::utils::missing_type_hints::check_return_type_hint(
                context,
                block_context.scope.get_class_like(),
                function_metadata,
                b"closure",
                self.return_type_hint.as_ref(),
                self.span(),
            );
        }

        // Check for imprecise type hints (bare `array` or `iterable`)
        for (i, parameter) in self.parameter_list.parameters.iter().enumerate() {
            crate::utils::missing_type_hints::check_imprecise_parameter_type_hint(
                context,
                function_metadata,
                parameter,
                i,
            );
        }

        crate::utils::missing_type_hints::check_imprecise_return_type_hint(
            context,
            function_metadata,
            b"closure",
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
            FunctionLikeBody::Statements(self.body.statements.as_slice(), self.body.span()),
            inferred_parameter_types,
            inferred_return_type,
        )?;

        if block_context.flags.inside_call() {
            inherit_too_wide_thrown_exceptions(context, block_context, &inner_block_context);
        }

        for referenced_variable in inner_block_context.references_to_external_scope {
            let inferred_type = inner_artifacts
                .static_local_types
                .as_ref()
                .filter(|_| block_context.locals.contains_key(&referenced_variable))
                .and_then(|types| types.get(&referenced_variable));
            let Some(inner_type) =
                inferred_type.cloned().or_else(|| inner_block_context.locals.remove(&referenced_variable))
            else {
                continue;
            };

            let existing_type = block_context.locals.remove(&referenced_variable);
            let variable_type = match &existing_type {
                Some(existing) => Rc::new(add_union_type(
                    Rc::unwrap_or_clone(inner_type),
                    existing,
                    context.codebase,
                    context.settings.combiner_options(),
                )),
                None => Rc::new(Rc::unwrap_or_clone(inner_type).as_nullable()),
            };

            if let Some(existing) = &existing_type {
                block_context.remove_descendants(context, referenced_variable, existing, Some(&variable_type));
            }

            block_context.locals.insert(referenced_variable, variable_type);
        }

        let resulting_closure = resolve_closure_like_type(
            context,
            s,
            function_metadata,
            &inner_block_context.scope,
            inner_block_context.flags.has_returned(),
            inner_artifacts,
            self.use_clause
                .as_ref()
                .is_some_and(|use_clause| use_clause.variables.iter().any(|variable| variable.ampersand.is_some())),
        );

        artifacts.set_expression_type(self, resulting_closure);

        if context.settings.find_unused_parameters {
            unused_parameter::check_unused_params(
                function_metadata,
                self.parameter_list.parameters.as_slice(),
                FunctionLikeBody::Statements(self.body.statements.as_slice(), self.body.span()),
                context,
            );
        }

        Ok(())
    }
}

/// Checks if the captured variable holds the closure that is being analyzed,
/// as in `$fn = function () use (&$fn) { ... }`.
fn is_closure_itself(variable_type: &TUnion, file: &File, span: Span) -> bool {
    variable_type.is_single()
        && matches!(
            variable_type.get_single(),
            TAtomic::Callable(TCallable::Alias(identifier)) if *identifier == FunctionLikeIdentifier::for_closure(file, span)
        )
}

pub(crate) fn widen_by_reference_type(union: &mut TUnion) {
    union.widen_literal_values();
    widen_by_reference_arrays(union);
}

pub(crate) fn widen_by_reference_arrays(union: &mut TUnion) {
    for atomic in union.types.to_mut() {
        if let TAtomic::Array(array) = atomic {
            if array.is_empty() {
                *atomic = TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                    Arc::new(get_arraykey()),
                    Arc::new(get_mixed()),
                )));
            } else {
                match array {
                    TArray::Keyed(keyed) => {
                        if keyed.parameters.is_none() {
                            keyed.parameters = Some((Arc::new(get_arraykey()), Arc::new(get_mixed())));
                        }
                        keyed.non_empty = false;
                    }
                    TArray::List(list) => {
                        if list.element_type.is_never() {
                            list.element_type = Arc::new(get_mixed());
                        }
                        list.known_count = None;
                        list.non_empty = false;
                    }
                }
            }
        }
    }
}

fn offsets_are_captured(path: &[u8], use_clause: &ClosureUseClause<'_>) -> bool {
    memchr::memmem::find_iter(path, b"[$").all(|start| {
        let name = &path[start + 1..];
        let end = name[1..]
            .iter()
            .position(|byte| !(byte.is_ascii_alphanumeric() || *byte == b'_'))
            .map_or(name.len(), |length| length + 1);

        use_clause.variables.iter().any(|use_variable| use_variable.variable.name == &name[..end])
    })
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = inferred_closure_return_type,
        code = indoc! {"
            <?php

            /**
             * @param (Closure(): 'Hello, World!') $fn
             */
            function x(Closure $fn)
            {
                echo $fn();
            }

            x(function (): string { return 'Hello, World!'; });
            x(function () { return 'Hello, World!'; });
        "}
    }

    test_analysis! {
        name = closure_use,
        code = indoc! {"
            <?php

            /**
             * Converts the given value into a tuple.
             *
             * @template T
             *
             * @param T $value
             *
             * @return array{0: T, 1: T}
             */
            function to_tuple(mixed $value): array
            {
                return [$value, $value];
            }

            /**
             * @template T
             * @template U
             *
             * @param list<T> $list
             * @param (Closure(T): U) $callback
             *
             * @return list<U>
             */
            function map_list(array $list, Closure $callback): array
            {
                $result = [];
                foreach ($list as $item) {
                    $result[] = $callback($item);
                }

                return $result;
            }

            function i_take_int(int $_i): void
            {
            }

            $integers = [1, 2, 3, 4, 5];
            $tuples = map_list(
                $integers,
                /**
                 * @param int $value
                 *
                 * @return array{0: int, 1: int}
                 */
                function (mixed $value, $_f = null) use ($integers): array {
                    return [$value, $value];
                },
            );

            foreach ($tuples as $tuple) {
                i_take_int($tuple[0]);
                i_take_int($tuple[1]);
                i_take_int($tuple); // error.
            }
        "},
        issues = [
            IssueCode::InvalidArgument,
        ]
    }

    test_analysis! {
        name = get_current_closure,
        code = indoc! {"
            <?php

            class Closure {
                public static function getCurrent(): Closure
                {
                    exit(0);
                }
            }

            $fibaonacci =
                function (int $n): int {
                    if ($n <= 1) {
                        return $n;
                    }

                    $fibaonacci = Closure::getCurrent();

                    return $fibaonacci($n - 1) + $fibaonacci($n - 2);
                };

            echo $fibaonacci(10);
        "}
    }

    test_analysis! {
        name = get_current_closure_inside_function,
        code = indoc! {"
            <?php

            class Closure {
                public static function getCurrent(): Closure
                {
                    exit(0);
                }
            }

            function fibaonacci(int $n): int {
                if ($n <= 1) {
                    return $n;
                }

                $fibaonacci = Closure::getCurrent();

                return $fibaonacci($n - 1) + $fibaonacci($n - 2);
            }

            echo fibaonacci(10);
        "},
        issues = [
            IssueCode::InvalidStaticMethodCall,
            IssueCode::ImpossibleAssignment,
            IssueCode::UnevaluatedCode,
        ]
    }

    test_analysis! {
        name = get_current_closure_inside_method,
        code = indoc! {"
            <?php

            class Closure {
                public static function getCurrent(): Closure
                {
                    exit(0);
                }
            }

            class Foo {
                public function fibaonacci(int $n): int {
                    if ($n <= 1) {
                        return $n;
                    }

                    $fibaonacci = Closure::getCurrent();

                    return $fibaonacci($n - 1) + $fibaonacci($n - 2);
                }
            }

            echo (new Foo())->fibaonacci(10);
        "},
        issues = [
            IssueCode::InvalidStaticMethodCall,
            IssueCode::ImpossibleAssignment,
            IssueCode::UnevaluatedCode,
        ]
    }

    test_analysis! {
        name = get_current_closure_in_global_scope,
        code = indoc! {"
            <?php

            class Closure {
                public static function getCurrent(): Closure
                {
                    exit(0);
                }
            }

            $_fn = Closure::getCurrent();
        "},
        issues = [
            IssueCode::InvalidStaticMethodCall,
            IssueCode::ImpossibleAssignment,
        ]
    }

    test_analysis! {
        name = undefined_reference_capture,
        code = indoc! {"
            <?php

            $fn = function () use (&$value) { $value = 1; };
            $fn();
            echo $value;
        "},
    }

    test_analysis! {
        name = undefined_value_capture,
        code = indoc! {"
            <?php

            $fn = function () use ($value) { $value = 1; };
        "},
        issues = [
            IssueCode::UndefinedVariable,
            IssueCode::UndefinedVariableInClosureUse,
        ]
    }

    test_analysis! {
        name = capture_by_reference_empty_array,
        code = indoc! {"
            <?php

            $seen = [];
            $isDuplicate = static function (string $key) use (&$seen): bool {
                if (isset($seen[$key])) {
                    return true;
                }

                $seen[$key] = true;
                return false;
            };
        "},
    }
}
