use mago_bytes::BytesDisplay;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::AttributeList;
use mago_syntax::cst::PartialArgument;

use crate::internal::checker::argument;
use crate::internal::checker::partial_application;
use crate::internal::context::Context;

#[inline]
pub fn check_attribute_list(attribute_list: &AttributeList, context: &mut Context<'_, '_, '_>) {
    if !context.version.is_supported(Feature::Attributes) {
        context.report(
            Issue::error("Attributes are only available in PHP 8.0 and above.")
                .with_annotation(Annotation::primary(attribute_list.span()).with_message("Attribute list used here."))
                .with_help("Upgrade to PHP 8.0 or above to use attributes."),
        );
    }

    for attr in &attribute_list.attributes {
        let name = BytesDisplay(attr.name.value());

        if let Some(list) = &attr.argument_list {
            let mut last_named_argument: Option<Span> = None;

            for argument in &list.arguments {
                match &argument {
                    PartialArgument::Positional(arg) => {
                        if let Some(ellipsis) = arg.ellipsis {
                            context.report(
                                Issue::error("Cannot use argument unpacking in attribute arguments.")
                                    .with_annotation(
                                        Annotation::primary(ellipsis).with_message("Argument unpacking used here."),
                                    )
                                    .with_annotation(
                                        Annotation::secondary(attr.name.span())
                                            .with_message(format!("Attribute `{name}` defined here.")),
                                    )
                                    .with_note("Unpacking arguments is not allowed in attribute arguments."),
                            );
                        } else if let Some(named_argument) = last_named_argument {
                            argument::report_positional_argument_after_named_argument(
                                arg.span(),
                                named_argument,
                                context,
                            );
                        }

                        if !arg.value.is_constant(&context.version, true) {
                            context.report(
                                Issue::error(format!(
                                    "Attribute `{name}` argument contains a non-constant expression."
                                ))
                                .with_annotations([
                                    Annotation::primary(arg.value.span())
                                        .with_message("Non-constant expression used here."),
                                    Annotation::secondary(attr.name.span())
                                        .with_message(format!("Attribute `{name}` defined here.")),
                                ])
                                .with_note("Attribute arguments must be constant expressions."),
                            );
                        }
                    }
                    PartialArgument::Named(arg) => {
                        last_named_argument = Some(arg.span());

                        if !arg.value.is_constant(&context.version, true) {
                            context.report(
                                Issue::error(format!(
                                    "Attribute `{name}` argument contains a non-constant expression."
                                ))
                                .with_annotations([
                                    Annotation::primary(arg.value.span())
                                        .with_message("Non-constant expression used here."),
                                    Annotation::secondary(attr.name.span())
                                        .with_message(format!("Attribute `{name}` defined here.")),
                                ])
                                .with_note("Attribute arguments must be constant expressions."),
                            );
                        }
                    }
                    _ => {
                        partial_application::report_disallowed_partial_argument(
                            argument,
                            "attribute arguments",
                            attr.name.span(),
                            format!("Attribute `{name}` defined here."),
                            context,
                        );
                    }
                }
            }
        }
    }
}
