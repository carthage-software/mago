use mago_allocator::Arena;
use std::rc::Rc;

use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::get_never;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Throw;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::PossiblyThrownGenericException;
use crate::error::AnalysisError;
use crate::utils::exception::get_throw_type_atomics;
use crate::utils::exception::get_throw_type_object_names;
use crate::utils::exception::is_structural_throw_type;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Throw<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let was_inside_throw = block_context.flags.inside_throw();
        block_context.flags.set_inside_throw(true);
        self.exception.analyze(context, block_context, artifacts)?;
        block_context.flags.set_inside_throw(was_inside_throw);
        block_context.flags.set_has_returned(true);
        if let Some(scope) = block_context.finally_scope.as_ref() {
            let mut finally_scope = scope.borrow_mut();

            for (variable, previous_type) in &block_context.locals {
                if let Some(finally_type) = finally_scope.locals.get_mut(variable) {
                    let resulting_type = combine_union_types(
                        previous_type.as_ref(),
                        finally_type.as_ref(),
                        context.codebase,
                        context.settings.combiner_options(),
                    );

                    finally_scope.locals.insert(*variable, Rc::new(resulting_type));
                } else {
                    let mut resulting_type = (**previous_type).clone();
                    resulting_type.set_possibly_undefined_from_try(true);

                    finally_scope.locals.insert(*variable, Rc::new(resulting_type));
                }
            }
        }

        if let Some(scope) = block_context.catch_scope.as_ref() {
            let mut catch_scope = scope.borrow_mut();

            for (variable, variable_type) in &block_context.locals {
                let resulting_type = match catch_scope.locals.get(variable) {
                    Some(existing_type) if existing_type == variable_type => continue,
                    Some(existing_type) => Rc::new(combine_union_types(
                        existing_type.as_ref(),
                        variable_type.as_ref(),
                        context.codebase,
                        context.settings.combiner_options(),
                    )),
                    None => Rc::clone(variable_type),
                };

                catch_scope.locals.insert(*variable, resulting_type);
            }
        }

        let instantiates_any_class = matches!(
            self.exception.unparenthesized(),
            Expression::Instantiation(instantiation)
                if !matches!(
                    instantiation.class,
                    Expression::Identifier(_) | Expression::Self_(_) | Expression::Static(_) | Expression::Parent(_)
                )
        );

        if let Some(exception_type) = artifacts.get_expression_type(self.exception) {
            for exception_atomic in exception_type.types.as_ref() {
                if exception_atomic.is_null() && exception_type.ignore_nullable_issues() && !exception_type.is_null() {
                    continue;
                }

                for thrown_atomic in get_throw_type_atomics(exception_atomic) {
                    if thrown_atomic.extends_or_implements(context.codebase, b"Throwable") {
                        let object_names = get_throw_type_object_names(context.codebase, &thrown_atomic);
                        if is_structural_throw_type(&thrown_atomic) {
                            let thrown_generic = PossiblyThrownGenericException {
                                atomic_type: thrown_atomic,
                                span: self.span(),
                                object_names,
                            };
                            block_context.possibly_thrown_generic_exceptions.insert(thrown_generic);
                        } else {
                            for object_name in object_names {
                                block_context
                                    .possibly_thrown_exceptions
                                    .entry(object_name)
                                    .or_default()
                                    .insert(self.span());
                            }
                        }
                    } else if !(instantiates_any_class && is_any_object(&thrown_atomic)) {
                        let exception_atomic_str = thrown_atomic.get_id();

                        context.collector.report_with_code(
                            IssueCode::InvalidThrow,
                            Issue::error(format!(
                                "Cannot throw type `{exception_atomic_str}` because it is not an instance of Throwable."
                            ))
                            .with_annotation(
                                Annotation::primary(self.span())
                                    .with_message(format!("This has type `{exception_atomic_str}`, not `Throwable`"))
                            )
                            .with_note(
                                "Only objects that implement the `Throwable` interface (like `Exception` or `Error`) can be thrown."
                            )
                            .with_help(
                                "Ensure the value being thrown is an instance of `Exception`, `Error`, or a subclass thereof."
                            ),
                        );
                    }
                }
            }
        }

        artifacts.set_expression_type(self, get_never());

        Ok(())
    }
}

fn is_any_object(atomic: &TAtomic) -> bool {
    match atomic {
        TAtomic::Object(TObject::Any) => true,
        TAtomic::GenericParameter(parameter) => {
            parameter.intersection_types.is_none() && parameter.constraint.types.iter().all(is_any_object)
        }
        _ => false,
    }
}
