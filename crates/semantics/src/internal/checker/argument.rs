use mago_database::file::HasFileId;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Argument;
use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::NamedArgument;
use mago_syntax::cst::PartialArgument;
use mago_syntax::cst::PartialArgumentList;
use mago_syntax::cst::PositionalArgument;

use crate::internal::context::Context;

/// A positional or named argument, read from a call's argument list or from a partial one.
enum ArgumentRef<'ast, 'arena> {
    Positional(&'ast PositionalArgument<'arena>),
    Named(&'ast NamedArgument<'arena>),
}

#[inline]
pub fn check_argument_list<'ast, 'arena>(
    argument_list: &'ast ArgumentList<'arena>,
    context: &mut Context<'_, 'ast, 'arena>,
) {
    let trailing_comma =
        argument_list.arguments.get_trailing_token().map(|comma| comma.span_for(context.source_file.file_id()));

    check_arguments(
        argument_list.arguments.iter().map(|argument| match argument {
            Argument::Positional(argument) => ArgumentRef::Positional(argument),
            Argument::Named(argument) => ArgumentRef::Named(argument),
        }),
        trailing_comma,
        context,
    );
}

/// Checks the arguments of an anonymous class, which PHP compiles as the arguments of a call.
#[inline]
pub fn check_partial_argument_list<'ast, 'arena>(
    argument_list: &'ast PartialArgumentList<'arena>,
    context: &mut Context<'_, 'ast, 'arena>,
) {
    let trailing_comma =
        argument_list.arguments.get_trailing_token().map(|comma| comma.span_for(context.source_file.file_id()));

    check_arguments(
        argument_list.arguments.iter().filter_map(|argument| match argument {
            PartialArgument::Positional(argument) => Some(ArgumentRef::Positional(argument)),
            PartialArgument::Named(argument) => Some(ArgumentRef::Named(argument)),
            _ => None,
        }),
        trailing_comma,
        context,
    );
}

#[inline]
pub fn report_positional_argument_after_named_argument(
    positional_argument: Span,
    named_argument: Span,
    context: &mut Context<'_, '_, '_>,
) {
    context.report(
        Issue::error("Cannot use positional argument after a named argument.")
            .with_annotation(Annotation::primary(positional_argument).with_message("Positional argument defined here."))
            .with_annotation(Annotation::secondary(named_argument).with_message("Named argument here."))
            .with_note("Positional arguments must come before named arguments."),
    );
}

fn check_arguments<'ast, 'arena>(
    arguments: impl Iterator<Item = ArgumentRef<'ast, 'arena>>,
    trailing_comma: Option<Span>,
    context: &mut Context<'_, 'ast, 'arena>,
) {
    let mut last_named_argument: Option<Span> = None;
    let mut last_unpacking: Option<Span> = None;

    for argument in arguments {
        match argument {
            ArgumentRef::Positional(positional_argument) => {
                if let Some(ellipsis) = positional_argument.ellipsis {
                    if let Some(last_named_argument) = last_named_argument {
                        context.report(
                            Issue::error("Cannot use argument unpacking after a named argument.")
                                .with_annotation(
                                    Annotation::primary(ellipsis.span()).with_message("Unpacking argument here."),
                                )
                                .with_annotation(
                                    Annotation::secondary(last_named_argument).with_message("Named argument here."),
                                )
                                .with_note("Unpacking arguments must come before named arguments."),
                        );
                    }

                    last_unpacking = Some(ellipsis.span());
                } else {
                    if let Some(named_argument) = last_named_argument {
                        report_positional_argument_after_named_argument(
                            positional_argument.span(),
                            named_argument,
                            context,
                        );
                    }

                    if let Some(unpacking) = last_unpacking {
                        context.report(
                            Issue::error("Cannot use positional argument after argument unpacking.")
                                .with_annotation(
                                    Annotation::primary(positional_argument.span())
                                        .with_message("Positional argument defined here."),
                                )
                                .with_annotation(
                                    Annotation::secondary(unpacking).with_message("Argument unpacking here."),
                                )
                                .with_note("Positional arguments must come before unpacking arguments."),
                        );
                    }
                }
            }
            ArgumentRef::Named(named_argument) => {
                if !context.version.is_supported(Feature::NamedArguments) {
                    context.report(
                        Issue::error("Named arguments are only available in PHP 8.0 and above.").with_annotation(
                            Annotation::primary(named_argument.span()).with_message("Named argument used here."),
                        ),
                    );
                }

                last_named_argument = Some(named_argument.span());
            }
        }
    }

    if !context.version.is_supported(Feature::TrailingCommaInFunctionCalls)
        && let Some(last_comma) = trailing_comma
    {
        context.report(
            Issue::error("Trailing comma in function calls is only available in PHP 7.3 and later.")
                .with_annotation(
                    Annotation::primary(last_comma).with_message("Trailing comma found here."),
                )
                .with_help(
                    "Remove the trailing comma to make the code compatible with PHP 7.2 and earlier versions, or upgrade to PHP 7.3 or later.",
                )
        );
    }
}
