#![allow(clippy::too_many_arguments)]

use mago_bytes::BytesDisplay;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Hint;
use mago_syntax::cst::Method;
use mago_syntax::cst::MethodBody;
use mago_syntax::cst::Modifier;
use mago_syntax::cst::ModifierSequenceExt;

use crate::internal::checker::MAGIC_METHOD_SEMANTICS;
use crate::internal::checker::MAGIC_METHOD_TYPES;
use crate::internal::checker::MAY_BE_NEVER;
use crate::internal::checker::MAY_BE_OBJECT;
use crate::internal::checker::MAY_BE_STATIC;
use crate::internal::checker::function_like::check_for_promoted_properties_outside_constructor;
use crate::internal::checker::function_like::check_no_discard_return_type;
use crate::internal::checker::function_like::check_parameter_list_trailing_comma;
use crate::internal::checker::hint_type_mask;
use crate::internal::checker::returns_generator;
use crate::internal::context::Context;

const NO_DISCARD_UNSUPPORTED_METHODS: [&[u8]; 7] =
    [b"__construct", b"__destruct", b"__clone", b"__set", b"__unset", b"__unserialize", b"__wakeup"];

#[inline]
pub fn check_method<'ast, 'arena>(
    method: &'ast Method<'arena>,
    method_name: &[u8],
    class_like_span: Span,
    class_like_name: &[u8],
    class_like_fqcn: &[u8],
    class_like_kind: &str,
    class_like_is_interface: bool,
    class_like_is_trait: bool,
    class_like_is_readonly: bool,
    context: &mut Context<'_, 'ast, 'arena>,
) {
    check_parameter_list_trailing_comma(&method.parameter_list, context);
    if !method_name.eq_ignore_ascii_case(b"__construct") {
        check_for_promoted_properties_outside_constructor(&method.parameter_list, context);
    }
    check_no_discard_return_type(&method.attribute_lists, method.return_type_hint.as_ref(), "method", context);

    let method_name_bytes = method_name;
    let method_name = BytesDisplay(method_name);
    let class_like_name = BytesDisplay(class_like_name);
    let class_like_fqcn = BytesDisplay(class_like_fqcn);

    if context.version.is_supported(Feature::NoDiscardAttribute)
        && NO_DISCARD_UNSUPPORTED_METHODS.iter().any(|name| method_name_bytes.eq_ignore_ascii_case(name))
        && !matches!(method.return_type_hint.as_ref().map(|hint| &hint.hint), Some(Hint::Void(_) | Hint::Never(_)))
    {
        for attribute in method.attribute_lists.iter().flat_map(|attribute_list| attribute_list.attributes.iter()) {
            if !context.get_name(attribute.name.span().start).eq_ignore_ascii_case(b"NoDiscard") {
                continue;
            }

            context.report(
                Issue::error(format!("Method `{class_like_name}::{method_name}` cannot be marked `#[\\NoDiscard]`."))
                    .with_annotation(
                        Annotation::primary(attribute.span()).with_message("`#[\\NoDiscard]` applied here."),
                    )
                    .with_annotation(
                        Annotation::secondary(method.name.span())
                            .with_message(format!("Method `{method_name}` declared here.")),
                    )
                    .with_help("Remove the `#[\\NoDiscard]` attribute."),
            );
        }
    }

    let mut last_static: Option<Span> = None;
    let mut last_final: Option<Span> = None;
    let mut last_abstract: Option<Span> = None;
    let mut last_visibility: Option<Span> = None;
    let mut is_public = true;
    for modifier in &method.modifiers {
        match modifier {
            Modifier::Static(_) => {
                if let Some(last_static) = last_static {
                    context.report(
                        Issue::error(format!(
                            "duplicate `static` modifier on method `{class_like_name}::{method_name}`"
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message("duplicate `static` modifier"),
                        )
                        .with_annotation(Annotation::primary(last_static).with_message("previous `static` modifier"))
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                    );
                }

                last_static = Some(modifier.span());
            }
            Modifier::Final(_) => {
                if let Some(abstract_modifier) = last_abstract {
                    context.report(
                        Issue::error(format!(
                            "method `{class_like_name}::{method_name}` cannot be both `final` and `abstract`"
                        ))
                        .with_annotation(Annotation::primary(modifier.span()).with_message("`final` modifier"))
                        .with_annotation(Annotation::primary(abstract_modifier).with_message("`abstract` modifier"))
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                    );
                }

                if let Some(last_final) = last_final {
                    context.report(
                        Issue::error(format!(
                            "duplicate `final` modifier on method `{class_like_name}::{method_name}`"
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message("duplicate `final` modifier"),
                        )
                        .with_annotation(Annotation::primary(last_final).with_message("previous `final` modifier"))
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                    );
                }

                last_final = Some(modifier.span());
            }
            Modifier::Abstract(_) => {
                if let Some(final_modifier) = last_final {
                    context.report(
                        Issue::error(format!(
                            "method `{class_like_name}::{method_name}` cannot be both `final` and `abstract`"
                        ))
                        .with_annotation(Annotation::primary(modifier.span()).with_message("`abstract` modifier"))
                        .with_annotation(Annotation::primary(final_modifier).with_message("`final` modifier"))
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                    );
                }

                if let Some(last_abstract) = last_abstract {
                    context.report(
                        Issue::error(format!(
                            "duplicate `abstract` modifier on method `{class_like_name}::{method_name}`"
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message("duplicate `abstract` modifier"),
                        )
                        .with_annotation(
                            Annotation::primary(last_abstract).with_message("previous `abstract` modifier"),
                        )
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                    );
                }

                last_abstract = Some(modifier.span());
            }
            Modifier::Readonly(_) => {
                context.report(
                    Issue::error("`readonly` modifier is not allowed on methods".to_string())
                        .with_annotation(Annotation::primary(modifier.span()).with_message("`readonly` modifier"))
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                );
            }
            Modifier::Private(_) | Modifier::Protected(_) | Modifier::Public(_) => {
                if let Some(last_visibility) = last_visibility {
                    context.report(
                        Issue::error(format!(
                            "duplicate visibility modifier on method `{class_like_name}::{method_name}`"
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message("duplicate visibility modifier"),
                        )
                        .with_annotation(
                            Annotation::primary(last_visibility).with_message("previous visibility modifier"),
                        )
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                    );
                } else {
                    if !matches!(modifier, Modifier::Public(_)) {
                        is_public = false;
                    }

                    last_visibility = Some(modifier.span());
                }
            }
            Modifier::PrivateSet(k) | Modifier::ProtectedSet(k) | Modifier::PublicSet(k) => {
                let modifier_name = BytesDisplay(k.value);

                context.report(
                    Issue::error(format!("`{modifier_name}` modifier is not allowed on methods"))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message(format!("`{modifier_name}` modifier")),
                        )
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                );
            }
        }
    }

    if !class_like_is_interface
        && !class_like_is_trait
        && let Some(abstract_modifier) = last_abstract
        && let Some(private_modifier) = method.modifiers.get_private()
    {
        context.report(
            Issue::error(format!("Abstract method `{class_like_name}::{method_name}` cannot be private."))
                .with_annotation(Annotation::primary(private_modifier.span()).with_message("`private` modifier"))
                .with_annotation(Annotation::primary(abstract_modifier).with_message("`abstract` modifier"))
                .with_annotation(
                    Annotation::secondary(method.span())
                        .with_message(format!("Method `{class_like_name}::{method_name}` defined here.")),
                )
                .with_annotation(
                    Annotation::secondary(class_like_span)
                        .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                )
                .with_help("Make the method `protected` or `public`, or remove the `abstract` modifier."),
        );
    }

    if method_name_bytes.eq_ignore_ascii_case(b"__construct") {
        for parameter in &method.parameter_list.parameters {
            if let Some(hooks) = &parameter.hooks
                && let Some(readonly) = parameter.modifiers.get_readonly()
            {
                let parameter_name = BytesDisplay(parameter.variable.name);

                context.report(
                    Issue::error(format!("Hooked property `{class_like_name}::{parameter_name}` cannot be readonly."))
                        .with_annotation(Annotation::primary(readonly.span()).with_message(format!(
                            "Property `{class_like_name}::{parameter_name}` is marked as readonly here."
                        )))
                        .with_annotation(
                            Annotation::secondary(hooks.span()).with_message("Property hooks are defined here."),
                        )
                        .with_annotation(
                            Annotation::secondary(parameter.variable.span())
                                .with_message(format!("Promoted property `{parameter_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                );
            }
        }
    }

    if !class_like_is_interface
        && last_abstract.is_none()
        && matches!(method.body, MethodBody::Concrete(_))
        && method_name_bytes.eq_ignore_ascii_case(b"__construct")
    {
        for parameter in &method.parameter_list.parameters {
            if !parameter.is_promoted_property()
                || parameter.hint.is_some()
                || parameter.hooks.is_some()
                || parameter.ellipsis.is_some()
            {
                continue;
            }

            let parameter_name = BytesDisplay(parameter.variable.name);
            let message = format!("Readonly property `{class_like_name}::{parameter_name}` must have a type hint.");

            if let Some(readonly) = parameter.modifiers.get_readonly()
                && context.version.is_supported(Feature::ReadonlyProperties)
            {
                context.report(
                    Issue::error(message)
                        .with_annotation(
                            Annotation::primary(readonly.span()).with_message("Property is marked as readonly here."),
                        )
                        .with_annotation(
                            Annotation::secondary(parameter.variable.span())
                                .with_message(format!("Promoted property `{parameter_name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                );
            } else if class_like_is_readonly {
                context.report(
                    Issue::error(message)
                        .with_annotation(
                            Annotation::primary(parameter.variable.span())
                                .with_message(format!("Promoted property `{parameter_name}` declared here.")),
                        )
                        .with_annotation(Annotation::secondary(class_like_span).with_message(format!(
                            "{class_like_kind} `{class_like_fqcn}` is readonly, making all properties implicitly readonly."
                        ))),
                );
            }
        }
    }

    for (magic_method, parameter_count, must_be_public, must_be_static, can_have_return_type) in MAGIC_METHOD_SEMANTICS
    {
        if method_name_bytes.eq_ignore_ascii_case(magic_method) {
            if let Some(count) = parameter_count {
                let found_count =
                    method.parameter_list.parameters.iter().filter(|param| param.ellipsis.is_none()).count();

                if found_count.ne(count) {
                    context.report(
                        Issue::error(format!(
                            "Magic method `{class_like_name}::{method_name}` must have exactly {count} parameters, found {found_count}."
                        ))
                        .with_annotation(Annotation::primary(method.parameter_list.span()))
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("Method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                    );
                } else if let Some(param) =
                    method.parameter_list.parameters.iter().take(*count).find(|param| param.ampersand.is_some())
                {
                    context.report(
                        Issue::error(format!(
                            "Magic method `{class_like_name}::{method_name}` cannot take parameters by reference."
                        ))
                        .with_annotation(Annotation::primary(param.span()))
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("Method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                    );
                }
            }

            if *must_be_public
                && !is_public
                && let Some(last_visibility) = last_visibility
            {
                context.report(
                    Issue::error(format!("Magic method `{class_like_name}::{method_name}` must be public."))
                        .with_annotation(
                            Annotation::primary(last_visibility).with_message("Non-Public visibility modifier."),
                        )
                        .with_annotation(
                            Annotation::secondary(method.span())
                                .with_message(format!("Method `{class_like_name}::{method_name}` defined here.",)),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        ),
                );
            }

            match last_static.as_ref() {
                Some(span) if !*must_be_static => {
                    context.report(
                        Issue::error(format!("Magic method `{class_like_name}::{method_name}` cannot be static."))
                            .with_annotation(Annotation::primary(*span).with_message("`static` modifier"))
                            .with_annotation(
                                Annotation::secondary(method.span())
                                    .with_message(format!("Method `{class_like_name}::{method_name}` defined here.",)),
                            )
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                            ),
                    );
                }
                None if *must_be_static => {
                    context.report(
                        Issue::error(format!("Magic method `{class_like_name}::{method_name}` must be static."))
                            .with_annotation(Annotation::primary(method.name.span()))
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}`")),
                            )
                            .with_annotation(
                                Annotation::secondary(method.span())
                                    .with_message(format!("Method `{class_like_name}::{method_name}` defined here.",)),
                            ),
                    );
                }
                _ => {}
            }

            if !*can_have_return_type && let Some(hint) = &method.return_type_hint {
                context.report(
                    Issue::error(format!(
                        "Magic method `{class_like_name}::{method_name}` cannot have a return type hint."
                    ))
                    .with_annotation(Annotation::primary(hint.span()))
                    .with_annotation(
                        Annotation::secondary(method.span())
                            .with_message(format!("Method `{class_like_name}::{method_name}` defined here.",)),
                    )
                    .with_annotation(
                        Annotation::secondary(class_like_span)
                            .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                    ),
                );
            }
        }
    }

    for (magic_method, parameter_types, return_type) in MAGIC_METHOD_TYPES {
        if !method_name_bytes.eq_ignore_ascii_case(magic_method) {
            continue;
        }

        for (parameter, (parameter_type, type_name)) in method.parameter_list.parameters.iter().zip(*parameter_types) {
            let Some(hint) = &parameter.hint else {
                continue;
            };

            if hint_type_mask(hint).0 & parameter_type == 0 {
                let parameter_name = BytesDisplay(parameter.variable.name);

                context.report(
                    Issue::error(format!(
                        "Parameter `{parameter_name}` of magic method `{class_like_name}::{method_name}` must be of type `{type_name}`."
                    ))
                    .with_annotation(Annotation::primary(hint.span()))
                    .with_annotation(
                        Annotation::secondary(method.span())
                            .with_message(format!("Method `{class_like_name}::{method_name}` defined here.",)),
                    )
                    .with_annotation(
                        Annotation::secondary(class_like_span)
                            .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                    ),
                );
            }
        }

        if let Some((allowed_type, type_name)) = return_type
            && let Some(hint) = &method.return_type_hint
        {
            let (mask, is_complex) = hint_type_mask(&hint.hint);
            let extra_types = mask & !allowed_type & !MAY_BE_STATIC;
            let is_complex = is_complex || mask & MAY_BE_STATIC != 0;

            if mask & MAY_BE_NEVER == 0 && (extra_types != 0 || (is_complex && *allowed_type != MAY_BE_OBJECT)) {
                context.report(
                    Issue::error(format!(
                        "Return type of magic method `{class_like_name}::{method_name}` must be `{type_name}`."
                    ))
                    .with_annotation(Annotation::primary(hint.span()))
                    .with_annotation(
                        Annotation::secondary(method.span())
                            .with_message(format!("Method `{class_like_name}::{method_name}` defined here.",)),
                    )
                    .with_annotation(
                        Annotation::secondary(class_like_span)
                            .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                    ),
                );
            }
        }
    }

    if !class_like_is_interface
        && last_abstract.is_none()
        && matches!(method.body, MethodBody::Concrete(_))
        && method_name_bytes.eq_ignore_ascii_case(b"__construct")
        && context.version.is_supported(Feature::AsymmetricVisibility)
    {
        for parameter in &method.parameter_list.parameters {
            if parameter.hint.is_some() || parameter.ellipsis.is_some() || parameter.modifiers.contains_readonly() {
                continue;
            }

            let Some(write_visibility) = parameter.modifiers.get_first_write_visibility() else {
                continue;
            };

            let parameter_name = BytesDisplay(parameter.variable.name);
            context.report(
                Issue::error(format!(
                    "Property `{class_like_name}::{parameter_name}` with asymmetric visibility must have a type hint."
                ))
                .with_annotation(
                    Annotation::primary(write_visibility.span()).with_message("Asymmetric visibility declared here."),
                )
                .with_annotation(
                    Annotation::secondary(parameter.variable.span())
                        .with_message(format!("Promoted property `{parameter_name}` declared here.")),
                )
                .with_annotation(
                    Annotation::secondary(class_like_span)
                        .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                )
                .with_help("Add a type hint to the property, or remove the set visibility."),
            );
        }
    }

    let mut is_abstract = false;
    match &method.body {
        MethodBody::Abstract(method_abstract_body) => {
            if !class_like_is_interface && last_abstract.is_none() {
                context.report(
                    Issue::error(format!(
                        "Non-Abstract method `{class_like_name}::{method_name}` must have a concrete body.",
                    ))
                    .with_annotation(Annotation::primary(method_abstract_body.span()))
                    .with_annotations([
                        Annotation::secondary(class_like_span)
                            .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        Annotation::secondary(method.span())
                            .with_message(format!("Method `{class_like_name}::{method_name}` defined here.")),
                    ]),
                );
            }

            is_abstract = true;
        }
        MethodBody::Concrete(body) => {
            if let Some(abstract_modifier) = last_abstract {
                is_abstract = true;

                context.report(
                    Issue::error(format!(
                        "Method `{class_like_name}::{method_name}` is abstract and cannot have a concrete body.",
                    ))
                    .with_annotation(Annotation::primary(body.span()))
                    .with_annotations([
                        Annotation::primary(abstract_modifier.span()),
                        Annotation::secondary(class_like_span)
                            .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        Annotation::secondary(method.span())
                            .with_message(format!("Method `{class_like_name}::{method_name}` defined here.")),
                    ]),
                );
            } else if class_like_is_interface {
                context.report(
                    Issue::error(format!(
                        "Interface method `{class_like_name}::{method_name}` is implicitly abstract and cannot have a concrete body.",
                    ))
                    .with_annotation(Annotation::primary(body.span()))
                    .with_annotations([
                        Annotation::secondary(class_like_span)
                            .with_message(format!("{class_like_kind} `{class_like_fqcn}` is defined here.")),
                        Annotation::secondary(method.span())
                            .with_message(format!("Method `{class_like_name}::{method_name}` defined here.")),
                    ]),
                );
            }

            let hint = if let Some(return_hint) = &method.return_type_hint {
                &return_hint.hint
            } else {
                return;
            };

            let returns = mago_syntax::utils::find_returns_in_block(body);

            match &hint {
                Hint::Void(_) => {
                    for r#return in returns {
                        if let Some(val) = &r#return.value {
                            context.report(
                                Issue::error(format!(
                                    "Method `{class_like_name}::{method_name}` with return type of `void` must not return a value.",
                                ))
                                .with_annotation(Annotation::primary(val.span()))
                                .with_annotations([
                                    Annotation::secondary(class_like_span).with_message(format!(
                                        "{class_like_kind} `{class_like_fqcn}` is defined here."
                                    )),
                                    Annotation::secondary(method.span()).with_message(format!(
                                        "Method `{class_like_name}::{method_name}` defined here.",
                                    )),
                                ])
                                .with_help("Remove the return type hint, or remove the return value."),
                            );
                        }
                    }
                }
                Hint::Never(_) => {
                    for r#return in returns {
                        context.report(
                            Issue::error(format!(
                                "Function `{class_like_name}::{method_name}` with return type of `never` must not return.",
                            ))
                            .with_annotation(Annotation::primary(r#return.span()))
                            .with_annotations([
                                Annotation::secondary(class_like_span).with_message(format!(
                                    "{class_like_kind} `{class_like_fqcn}` is defined here."
                                )),
                                Annotation::secondary(method.span()).with_message(format!(
                                    "Method `{class_like_name}::{method_name}` defined here.",
                                )),
                            ])
                            .with_help("Remove the return type hint, or remove the return statement."),
                        );
                    }
                }
                _ if !returns_generator(context, body, hint) => {
                    for r#return in returns {
                        if r#return.value.is_none() {
                            context.report(
                                Issue::error(format!(
                                    "Method `{class_like_name}::{method_name}` with return type must return a value.",
                                ))
                                .with_annotation(Annotation::primary(r#return.span()))
                                .with_annotations([
                                    Annotation::secondary(class_like_span).with_message(format!(
                                        "{class_like_kind} `{class_like_fqcn}` is defined here."
                                    )),
                                    Annotation::secondary(method.span()).with_message(format!(
                                        "Method `{class_like_name}::{method_name}` defined here.",
                                    )),
                                ])
                                .with_note("Did you mean `return null;` instead of `return;`?")
                                .with_help("Add a return value to the statement."),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if is_abstract && method_name_bytes.eq_ignore_ascii_case(b"__construct") {
        for parameter in &method.parameter_list.parameters {
            if parameter.is_promoted_property() {
                context.report(
                    Issue::error("Promoted properties are not allowed in abstract constructors.")
                        .with_annotation(
                            Annotation::primary(parameter.span()).with_message("Promoted property used here."),
                        )
                        .with_help(
                            "Remove the promoted property from the constructor or make the constructor concrete.",
                        ),
                );
            }
        }
    }
}
