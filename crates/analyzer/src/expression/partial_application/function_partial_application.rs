use mago_allocator::Arena;
use std::borrow::Cow;

use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::cast::cast_atomic_to_callable;
use mago_codex::ttype::expander::get_parameter_dependent_signature_of_function_like_identifier;
use mago_codex::ttype::expander::get_signature_of_function_like_identifier;
use mago_codex::ttype::get_mixed_closure;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionPartialApplication;
use mago_word::WordMap;
use mago_word::ascii_lowercase_word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::partial_application::create_closure_from_partial_application;
use crate::expression::partial_application::report_deprecated_first_class_callable;
use crate::invocation::Invocation;
use crate::invocation::InvocationArgumentsSource;
use crate::invocation::InvocationTarget;
use crate::invocation::InvocationTargetParameter;
use crate::invocation::analyzer::analyze_invocation;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for FunctionPartialApplication<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let callables: Vec<TCallable> =
            resolve_function_callable_types(context, block_context, artifacts, self.function)?
                .into_iter()
                .map(std::borrow::Cow::into_owned)
                .collect();

        let resulting_type = if self.argument_list.is_first_class_callable() {
            let callable_types: Vec<TAtomic> = callables
                .into_iter()
                .map(|callable| {
                    let signature = match callable {
                        TCallable::Signature(mut sig) => {
                            sig.is_closure = true;
                            sig
                        }
                        TCallable::Alias(id) => {
                            match get_signature_of_function_like_identifier(&id, context.codebase) {
                                Some(mut sig) => {
                                    sig.is_closure = true;
                                    sig
                                }
                                None => return TAtomic::Callable(TCallable::Alias(id)),
                            }
                        }
                    };

                    TAtomic::Callable(TCallable::Signature(signature))
                })
                .collect();

            if callable_types.is_empty() { get_mixed_closure() } else { TUnion::from_vec(callable_types) }
        } else {
            let mut closure_types = Vec::new();
            for callable in callables {
                let identifier = match &callable {
                    TCallable::Alias(identifier) => Some(*identifier),
                    TCallable::Signature(signature) => signature.get_source(),
                };
                let (signature, invocation_target) = if let Some(identifier) = identifier {
                    let signature = match &callable {
                        TCallable::Signature(signature) if identifier.is_closure() => signature.clone(),
                        _ => {
                            let Some(signature) = get_parameter_dependent_signature_of_function_like_identifier(
                                &identifier,
                                context.codebase,
                            ) else {
                                continue;
                            };

                            signature
                        }
                    };

                    let Some(metadata) = context.codebase.get_function_like(&identifier) else {
                        continue;
                    };

                    let mut target = InvocationTarget::FunctionLike {
                        identifier,
                        metadata,
                        inferred_return_type: if identifier.is_closure() {
                            signature.return_type.clone()
                        } else {
                            None
                        },
                        effective_signature: None,
                        method_context: None,
                        span: self.function.span(),
                    };

                    target.bind_closure_parameters(&signature);
                    (signature, target)
                } else if let TCallable::Signature(signature) = &callable {
                    let target = InvocationTarget::Callable {
                        source: None,
                        signature: signature.clone(),
                        effective_signature: None,
                        span: self.function.span(),
                    };

                    (signature.clone(), target)
                } else {
                    continue;
                };

                let original_parameters: Vec<_> =
                    signature.get_parameters().iter().map(InvocationTargetParameter::Callable).collect();

                let mut invocation = Invocation::new(
                    invocation_target,
                    InvocationArgumentsSource::PartialArgumentList(&self.argument_list),
                    self.span(),
                );

                let mut template_result = TemplateResult::default();
                let mut parameter_types = WordMap::default();

                analyze_invocation(
                    context,
                    block_context,
                    artifacts,
                    &mut invocation,
                    None,
                    None,
                    &mut template_result,
                    &mut parameter_types,
                )?;

                closure_types.push(create_closure_from_partial_application(
                    context,
                    &invocation,
                    &signature,
                    &self.argument_list,
                    &original_parameters,
                    &template_result,
                    &parameter_types,
                ));
            }

            if closure_types.is_empty() { get_mixed_closure() } else { TUnion::from_vec(closure_types) }
        };

        if self.argument_list.is_first_class_callable() {
            report_deprecated_first_class_callable(context, block_context, &resulting_type, self.span());
        }

        artifacts.set_expression_type(self, resulting_type);

        Ok(())
    }
}

fn resolve_function_callable_types<'ctx, 'arena, 'artifacts, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &'artifacts mut AnalysisArtifacts,
    expression: &Expression<'arena>,
) -> Result<Vec<Cow<'artifacts, TCallable>>, AnalysisError>
where
    A: Arena,
{
    if let Expression::Identifier(function_name) = expression {
        let name = word(context.resolved_names.get(function_name));
        let unqualified_name = word(function_name.value());
        let may_fall_back = function_name.is_local() && !context.resolved_names.is_imported(function_name);
        artifacts.symbol_references.add_reference_to_symbol(&block_context.scope, name.to_ascii_lowercase(), false);

        let identifier = if context.codebase.function_exists(name.as_bytes()) {
            FunctionLikeIdentifier::Function(name)
        } else if may_fall_back
            && unqualified_name != name
            && context.codebase.function_exists(unqualified_name.as_bytes())
        {
            FunctionLikeIdentifier::Function(unqualified_name)
        } else {
            if may_fall_back && unqualified_name != name {
                artifacts.symbol_references.add_reference_to_symbol(
                    &block_context.scope,
                    unqualified_name.to_ascii_lowercase(),
                    false,
                );
            }

            let issue = if !may_fall_back || unqualified_name == name {
                Issue::error(format!("Function `{name}` could not be found.")).with_annotation(
                    Annotation::primary(expression.span())
                        .with_message(format!("Undefined function `{name}` called here")),
                )
            } else {
                Issue::error(format!(
                    "Could not find definition for function `{name}` (also tried as `{unqualified_name}` in a broader scope)."
                )).with_annotation(
                    Annotation::primary(expression.span()).with_message(format!("Attempted to use function `{name}` which is undefined")),
                ).with_note(
                    format!("Neither `{name}` (e.g., in current namespace) nor `{unqualified_name}` (e.g., global fallback) could be resolved."),
                )
            };

            context.collector.report_with_code(
                IssueCode::NonExistentFunction,
                issue.with_note("This often means the function is misspelled, not imported correctly (e.g., missing `use` statement for namespaced functions), or not defined/autoloaded.")
                    .with_help(format!("Check for typos in `{name}`. Verify namespace imports if applicable, and ensure the function is defined and accessible."))
            );

            return Ok(vec![]);
        };

        if let FunctionLikeIdentifier::Function(function_name) = identifier {
            artifacts.symbol_references.add_reference_to_symbol(
                &block_context.scope,
                ascii_lowercase_word(function_name.as_ref()),
                false,
            );
        }

        return Ok(vec![Cow::Owned(TCallable::Alias(identifier))]);
    }

    let was_inside_call = block_context.flags.inside_call();
    block_context.flags.set_inside_call(true);
    expression.analyze(context, block_context, artifacts)?;
    block_context.flags.set_inside_call(was_inside_call);

    let Some(expression_type) = artifacts.get_expression_type(expression) else {
        return Ok(vec![]);
    };

    let mut targets = vec![];
    for atomic in expression_type.types.as_ref() {
        let as_callable = cast_atomic_to_callable(atomic, context.codebase, None);

        let Some(callable) = as_callable else {
            if atomic.is_never() {
                continue;
            }

            if atomic.is_null() && expression_type.ignore_nullable_issues() {
                continue;
            }

            if atomic.is_false() && expression_type.ignore_falsable_issues() {
                continue;
            }

            let type_name = atomic.get_id();

            context.collector.report_with_code(
                IssueCode::InvalidCallable,
                Issue::error(format!(
                    "Expression of type `{type_name}` cannot be treated as a callable.",
                ))
                .with_annotation(
                    Annotation::primary(expression.span())
                        .with_message(format!("This expression (type `{type_name}` ) is not a valid callable"))
                )
                .with_note("To be callable, an expression must resolve to a function name (string), a Closure, an invocable object (object with `__invoke` method), or an array representing a static/instance method.")
                .with_help("Ensure the expression evaluates to a callable type. If it's a variable, check its assigned type. If it's a string, ensure it's a defined function name or valid callable array syntax.".to_string()),
            );

            continue;
        };

        targets.push(callable);
    }

    Ok(targets)
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = closure_creation_carries_func_metadata,
        code = indoc! {r#"
            <?php

            function strlen(string $_string): int { return 1; }

            (((((((((strlen(...)))(...))(...))(...))(...))(...))(...))(...))(...)(str: "hello");
        "#},
        issues = [
            IssueCode::InvalidNamedArgument,
        ],
    }

    test_analysis! {
        name = closure_creation_carries_happy_path,
        code = indoc! {r#"
            <?php

            function strlen(string $_string): int { return 1; }

            (((((((((strlen(...)))(...))(...))(...))(...))(...))(...))(...))(...)(_string: "hello");
        "#},
    }

    test_analysis! {
        name = closure_creation_carries_templates,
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

            /**
             * @template T
             * @param list<T> $list
             * @return list<array{T, T}>
             */
            function duplicates_list(array $list): array
            {
                return map_list($list, to_tuple(...));
            }

            function i_take_int(int $_i): void
            {
            }

            $integers = [1, 2, 3, 4, 5];
            $tuples = duplicates_list($integers);

            foreach ($tuples as $tuple) {
                i_take_int($tuple[0]);
                i_take_int($tuple[1]);
                i_take_int($tuple); // error.
            }
        "},
        issues = [
            IssueCode::InvalidArgument, // `$tuple` is a tuple/list, not an `int`.
        ],
    }
}
