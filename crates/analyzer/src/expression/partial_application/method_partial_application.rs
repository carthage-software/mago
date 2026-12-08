use mago_allocator::Arena;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::expander::expand_union;
use mago_codex::ttype::expander::get_parameter_dependent_signature_of_function_like_identifier;
use mago_codex::ttype::expander::get_signature_of_function_like_identifier;
use mago_codex::ttype::template::TemplateResult;
use mago_span::HasSpan;
use mago_syntax::cst::MethodPartialApplication;
use mago_word::WordMap;
use mago_word::ascii_lowercase_word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::partial_application::combine_partial_application_closures;
use crate::expression::partial_application::create_closure_from_first_class_callable;
use crate::expression::partial_application::create_closure_from_partial_application;
use crate::expression::partial_application::establish_unresolved_methods;
use crate::expression::partial_application::report_deprecated_first_class_callable;
use crate::invocation::Invocation;
use crate::invocation::InvocationArgumentsSource;
use crate::invocation::InvocationTarget;
use crate::invocation::InvocationTargetParameter;
use crate::invocation::MethodInvocationKind;
use crate::invocation::MethodTargetContext;
use crate::invocation::analyzer::analyze_invocation;
use crate::invocation::template_result::populate_template_result_from_invocation;
use crate::resolver::method::resolve_method_targets;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for MethodPartialApplication<'arena> {
    #[allow(clippy::expect_used)]
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let mut method_resolution = resolve_method_targets(
            context,
            block_context,
            artifacts,
            self.object,
            &self.method,
            false,
            self.arrow.span(),
            self.span(),
        )?;

        let has_external_target = establish_unresolved_methods(
            context,
            artifacts,
            &mut method_resolution,
            &self.argument_list,
            self.span(),
            MethodInvocationKind::Instance,
        )?;

        for resolved_method in &method_resolution.resolved_methods {
            let class_name = ascii_lowercase_word(resolved_method.method_identifier.get_class_name().as_ref());
            let method_name = resolved_method.method_identifier.get_method_name();
            artifacts.symbol_references.add_reference_to_class_member(
                &block_context.scope,
                (class_name, method_name),
                false,
            );
        }

        let has_invalid_target = method_resolution.has_invalid_target;
        let resulting_type = if self.argument_list.is_first_class_callable() {
            let mut closure_types = Vec::new();
            for resolved_method in method_resolution.resolved_methods {
                let identifier = FunctionLikeIdentifier::Method(
                    resolved_method.method_identifier.get_class_name(),
                    resolved_method.method_identifier.get_method_name(),
                );

                let signature_identifier = FunctionLikeIdentifier::Method(
                    resolved_method.classname,
                    resolved_method.method_identifier.get_method_name(),
                );

                let Some(mut signature) =
                    get_signature_of_function_like_identifier(&signature_identifier, context.codebase)
                else {
                    continue;
                };

                let Some(method_metadata) = context.codebase.get_function_like(&identifier) else {
                    continue;
                };

                // `static` in the return type, also nested (`list<static>`), is the receiver, with its type arguments.
                if let Some(declared_return_type) = &method_metadata.return_type_metadata
                    && declared_return_type.type_union.types.iter().any(|atomic| {
                        atomic.is_static()
                            || atomic
                                .get_all_child_nodes()
                                .into_iter()
                                .any(|node| matches!(node, TypeRef::Atomic(nested) if nested.is_static()))
                    })
                    && let Some(return_type) = signature.get_return_type_mut()
                {
                    let mut expanded = declared_return_type.type_union.clone();
                    expand_union(
                        context.codebase,
                        &mut expanded,
                        &TypeExpansionOptions {
                            self_class: Some(resolved_method.classname),
                            static_class_type: resolved_method.static_class_type.clone(),
                            ..Default::default()
                        },
                    );
                    *return_type = expanded;
                }

                let class_metadata = context
                    .codebase
                    .get_class_like(resolved_method.classname.as_bytes())
                    .expect("class-like metadata should exist for resolved method");

                let invocation_target = InvocationTarget::FunctionLike {
                    identifier,
                    metadata: method_metadata,
                    inferred_return_type: None,
                    effective_signature: None,
                    method_context: Some(MethodTargetContext {
                        invocation_kind: MethodInvocationKind::Instance,
                        declaring_method_id: Some(resolved_method.method_identifier),
                        class_like_metadata: class_metadata,
                        class_type: resolved_method.static_class_type,
                        declaring_object_type: resolved_method.declaring_object,
                    }),
                    span: self.method.span(),
                };

                let invocation = Invocation::new(
                    invocation_target,
                    InvocationArgumentsSource::PartialArgumentList(&self.argument_list),
                    self.span(),
                );
                let mut template_result = TemplateResult::default();
                populate_template_result_from_invocation(context, &invocation, &mut template_result);

                closure_types.push(create_closure_from_first_class_callable(context, signature, &template_result));
            }

            combine_partial_application_closures(closure_types, has_external_target, has_invalid_target)
        } else {
            let mut closure_types = Vec::new();
            for resolved_method in method_resolution.resolved_methods {
                let identifier = FunctionLikeIdentifier::Method(
                    resolved_method.method_identifier.get_class_name(),
                    resolved_method.method_identifier.get_method_name(),
                );

                let Some(signature) =
                    get_parameter_dependent_signature_of_function_like_identifier(&identifier, context.codebase)
                else {
                    continue;
                };

                let Some(method_metadata) = context.codebase.get_function_like(&identifier) else {
                    continue;
                };

                let class_metadata = context
                    .codebase
                    .get_class_like(resolved_method.classname.as_bytes())
                    .expect("class-like metadata should exist for resolved method");

                let method_target_context = MethodTargetContext {
                    invocation_kind: MethodInvocationKind::Instance,
                    declaring_method_id: Some(resolved_method.method_identifier),
                    class_like_metadata: class_metadata,
                    class_type: resolved_method.static_class_type,
                    declaring_object_type: resolved_method.declaring_object,
                };

                let original_parameters: Vec<_> =
                    method_metadata.parameters.iter().map(InvocationTargetParameter::FunctionLike).collect();

                let invocation_target = InvocationTarget::FunctionLike {
                    identifier,
                    metadata: method_metadata,
                    inferred_return_type: None,
                    effective_signature: None,
                    method_context: Some(method_target_context),
                    span: self.method.span(),
                };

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
                    Some((resolved_method.classname, None)),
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

            combine_partial_application_closures(closure_types, has_external_target, has_invalid_target)
        };

        if self.argument_list.is_first_class_callable() {
            report_deprecated_first_class_callable(context, block_context, &resulting_type, self.span());
        }

        artifacts.set_expression_type(self, resulting_type);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::code::IssueCode;
    use crate::test_analysis;
    use indoc::indoc;

    test_analysis! {
        name = method_closure_creation_happy_path,
        code = indoc! {r#"
            <?php
            class Greeter {
                public function greet(string $name): string {
                    return "Hello, " . $name;
                }
            }

            /** @param (callable(string):string) $cb */
            function call_it(callable $cb): void {
                echo $cb("World");
            }

            $greeter = new Greeter();
            $closure = $greeter->greet(...);
            call_it($closure);
        "#},
        issues = []
    }

    test_analysis! {
        name = method_closure_creation_on_non_object,
        code = indoc! {r#"
            <?php
            $my_string = "hello";
            $closure = $my_string->method(...);
        "#},
        issues = [
            IssueCode::InvalidMethodAccess,
            IssueCode::ImpossibleAssignment,
        ]
    }

    test_analysis! {
        name = method_closure_creation_on_ambiguous_object,
        code = indoc! {"
            <?php
            /** @param object $obj */
            function test($obj) {
                $_closure = $obj->method(...);
            }
        "},
        issues = [
            IssueCode::AmbiguousObjectMethodAccess,
        ]
    }

    test_analysis! {
        name = method_closure_creation_basic_happy_path,
        code = indoc! {r#"
            <?php
            class Greeter {
                public function greet(string $name): string {
                    return "Hello, " . $name;
                }
            }
            /** @param callable(string):string $cb */
            function call_it(callable $cb): void {
                echo $cb("World");
            }

            $greeter = new Greeter();
            $closure = $greeter->greet(...);
            call_it($closure);
        "#},
        issues = []
    }

    test_analysis! {
        name = method_closure_creation_from_parent_method,
        code = indoc! {r#"
            <?php
            class ParentGreeter {
                public function say_hi(): string { return "hi"; }
            }

            class ChildGreeter extends ParentGreeter {}

            /** @param callable():string $_cb */
            function call_it(callable $_cb): void {}

            $greeter = new ChildGreeter();
            $closure = $greeter->say_hi(...);
            call_it($closure);
        "#},
    }

    test_analysis! {
        name = method_closure_creation_from_interface_method,
        code = indoc! {"
            <?php
            interface Logger { public function log(string $message): void; }
            class FileLogger implements Logger {
                public function log(string $message): void {}
            }

            /** @param callable(string):void $_cb */
            function call_it(callable $_cb): void {}

            $logger = new FileLogger();
            $closure = $logger->log(...);
            call_it($closure);
        "},
    }

    test_analysis! {
        name = method_closure_creation_with_dynamic_literal_string_name,
        code = indoc! {r#"
            <?php
            class DynamicCaller {
                public function method(): int { return 1; }
            }

            /** @param callable():int $_cb */
            function call_it(callable $_cb): void {}

            $obj = new DynamicCaller();
            $method = "method";
            $closure = $obj->{$method}(...);
            call_it($closure);
        "#},
        issues = []
    }

    test_analysis! {
        name = method_closure_creation_non_existent_method,
        code = indoc! {"
            <?php
            class MyClass {}
            $obj = new MyClass();
            $closure = $obj->undefinedMethod(...);
        "},
        issues = [
            IssueCode::NonExistentMethod,
            IssueCode::ImpossibleAssignment,
        ]
    }

    test_analysis! {
        name = method_closure_creation_on_non_object_type,
        code = indoc! {r#"
            <?php
            $my_string = "hello";
            $closure = $my_string->method(...);
        "#},
        issues = [
            IssueCode::InvalidMethodAccess,
            IssueCode::ImpossibleAssignment,
        ]
    }

    test_analysis! {
        name = method_closure_creation_on_definitely_null,
        code = indoc! {"
            <?php
            $obj = null;
            $closure = $obj->method(...);
        "},
        issues = [
            IssueCode::MethodAccessOnNull,
            IssueCode::ImpossibleAssignment,
        ]
    }

    test_analysis! {
        name = method_closure_creation_on_possibly_null_object,
        code = indoc! {"
            <?php
            class MyClass { public function method(): void {} }
            /** @param MyClass|null $obj */
            function test($obj) {
                $_closure = $obj->method(...);
            }
        "},
        issues = [
            IssueCode::PossibleMethodAccessOnNull,
        ]
    }

    test_analysis! {
        name = method_closure_creation_on_mixed_type,
        code = indoc! {"
            <?php
            /** @param mixed $obj */
            function test($obj) {
                $_closure = $obj->method(...);
            }
        "},
        issues = [
            IssueCode::MixedMethodAccess,
        ]
    }

    test_analysis! {
        name = method_closure_creation_on_generic_object,
        code = indoc! {"
            <?php
            /** @param object $obj */
            function test($obj) {
                $_closure = $obj->method(...);
            }
        "},
        issues = [
            IssueCode::AmbiguousObjectMethodAccess,
        ]
    }

    test_analysis! {
        name = method_closure_creation_with_string_name,
        code = indoc! {r#"
            <?php
            class DynamicCaller {
                public function method_foo(): int { return 1; }
            }
            $obj = new DynamicCaller();
            $methodName = "method" . "_foo"; // non-literal string

            $_closure = $obj->{$methodName}(...);
        "#},
    }

    test_analysis! {
        name = method_closure_creation_with_invalid_selector_type,
        code = indoc! {"
            <?php
            class DynamicCaller {
                public function methodA(): int { return 1; }
            }
            $obj = new DynamicCaller();
            $methodName = 123;
            $_closure = $obj->{$methodName}(...);
        "},
        issues = [
            IssueCode::InvalidMemberSelector,
            IssueCode::ImpossibleAssignment,
        ]
    }

    test_analysis! {
        name = method_closure_creation_on_union_of_object_and_non_object,
        code = indoc! {"
            <?php

            class MyClass { public function method(): void {} }

            function test(MyClass|int $val) {
                $_closure = $val->method(...);
            }
        "},
        issues = [
            IssueCode::InvalidMethodAccess,
        ]
    }

    test_analysis! {
        name = method_closure_creation_on_union_where_one_lacks_method,
        code = indoc! {"
            <?php
            class ClassA { public function thing(): void {} }
            class ClassB { /* has no thing method */ }

            function test(ClassA|ClassB $obj) {
                $_closure = $obj->thing(...);
            }
        "},
        issues = [
            IssueCode::NonExistentMethod,
        ]
    }
}
