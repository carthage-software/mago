use mago_bytes::BytesDisplay;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::AnonymousClass;
use mago_syntax::cst::ArrowFunction;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Closure;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Function;
use mago_syntax::cst::Literal;
use mago_syntax::cst::Modifier;
use mago_syntax::cst::ModifierSequenceExt;
use mago_syntax::cst::NullSafePropertyAccess;
use mago_syntax::cst::Property;
use mago_syntax::cst::PropertyAccess;
use mago_syntax::cst::PropertyHook;
use mago_syntax::cst::PropertyHookBody;
use mago_syntax::cst::PropertyHookConcreteBody;
use mago_syntax::cst::PropertyItem;
use mago_syntax::cst::Sequence;
use mago_syntax::cst::Variable;
use mago_syntax::walker::Walker;

use crate::internal::checker::MAY_BE_CALLABLE;
use crate::internal::checker::function_like::check_for_promoted_properties_outside_constructor;
use crate::internal::checker::hint_type_mask;
use crate::internal::context::Context;

/// PHP rejects a set visibility wider than the read visibility, such as `protected public(set)`.
pub fn check_set_visibility_is_not_wider(
    modifiers: &Sequence<'_, Modifier<'_>>,
    property_name: &str,
    context: &mut Context<'_, '_, '_>,
) {
    let rank = |modifier: &Modifier<'_>| match modifier {
        Modifier::Private(_) | Modifier::PrivateSet(_) => 0,
        Modifier::Protected(_) | Modifier::ProtectedSet(_) => 1,
        _ => 2,
    };

    let Some(write_visibility) = modifiers.get_first_write_visibility() else {
        return;
    };

    let read_visibility = modifiers.get_first_read_visibility();
    if rank(write_visibility) <= read_visibility.map_or(2, rank) {
        return;
    }

    let mut issue =
        Issue::error(format!("Visibility of property `{property_name}` must not be weaker than its set visibility."))
            .with_annotation(
                Annotation::primary(write_visibility.span()).with_message("Set visibility is wider here."),
            );

    if let Some(read_visibility) = read_visibility {
        issue = issue.with_annotation(Annotation::secondary(read_visibility.span()).with_message("Read visibility."));
    }

    context.report(issue.with_help("Make the set visibility as narrow as the read visibility, or narrower."));
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub fn check_property(
    property: &Property,
    class_like_span: Span,
    class_like_kind: &str,
    class_like_name: &[u8],
    class_like_fqcn: &[u8],
    class_like_is_interface: bool,
    class_like_is_abstract: bool,
    class_like_is_readonly: bool,
    class_like_has_parent: bool,
    context: &mut Context<'_, '_, '_>,
) {
    let class_like_name = BytesDisplay(class_like_name);
    let class_like_fqcn = BytesDisplay(class_like_fqcn);
    let first_variable = property.first_variable();
    let first_variable_name = BytesDisplay(first_variable.name);

    let modifiers = property.modifiers();
    check_set_visibility_is_not_wider(modifiers, &format!("{class_like_name}::{first_variable_name}"), context);

    let mut last_final: Option<Span> = None;
    let mut last_static: Option<Span> = None;
    let mut last_readonly: Option<Span> = None;
    let mut last_abstract: Option<Span> = None;
    let mut last_private: Option<Span> = None;
    let mut last_read_visibility: Option<Span> = None;
    let mut last_write_visibility: Option<Span> = None;

    for modifier in modifiers {
        match modifier {
            Modifier::Abstract(_) => {
                let is_hooked_property = matches!(property, Property::Hooked(_));
                let class_like_is_trait = class_like_kind == "trait";
                let class_allows_abstract = class_like_is_abstract || class_like_is_interface || class_like_is_trait;

                if !is_hooked_property || !class_allows_abstract {
                    context.report(
                        Issue::error(format!(
                            "Property `{class_like_name}::{first_variable_name}` cannot be declared abstract"
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span())
                                .with_message("`abstract` modifier cannot be used on properties"),
                        )
                        .with_annotation(
                            Annotation::secondary(first_variable.span())
                                .with_message(format!("Property `{first_variable_name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                last_abstract = Some(modifier.span());
            }
            Modifier::Static(_) => {
                if let Some(last_readonly) = last_readonly {
                    context.report(
                        Issue::error(format!(
                            "Readonly property `{class_like_name}::{first_variable_name}` cannot be static."
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span())
                                .with_message("`static` modifier cannot be used on readonly properties."),
                        )
                        .with_annotation(
                            Annotation::primary(last_readonly).with_message("Property is marked as readonly here."),
                        )
                        .with_annotation(
                            Annotation::secondary(first_variable.span())
                                .with_message(format!("Property `{first_variable_name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                if let Some(last_static) = last_static {
                    context.report(
                        Issue::error(format!(
                            "Property `{class_like_name}::{first_variable_name}` has multiple `static` modifiers."
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message("Duplicate `static` modifier."),
                        )
                        .with_annotation(Annotation::secondary(last_static).with_message("Previous `static` modifier."))
                        .with_annotation(
                            Annotation::secondary(first_variable.span())
                                .with_message(format!("Property `{first_variable_name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                if let Some(last_visibility) = last_write_visibility
                    && !context.version.is_supported(Feature::AsymmetricVisibilityForStaticProperties)
                {
                    context.report(
                            Issue::error(format!(
                                "Asymmetric visibility for static property `{class_like_name}::{first_variable_name}` is not available in your current PHP version, this feature was introduced in PHP 8.5.",
                            ))
                            .with_annotation(
                                Annotation::primary(last_visibility).with_message("This write visibility modifier is used here"),
                            )
                            .with_annotation(
                                Annotation::secondary(modifier.span()).with_message("On this static property"),
                            )
                            .with_annotation(
                                Annotation::secondary(first_variable.span()).with_message(format!("Static property `{first_variable_name}`")),
                            )
                            .with_note(
                                "PHP 8.4 introduced asymmetric visibility for properties, and PHP 8.5 extended this support to static properties."
                            )
                            .with_help(
                                "To use this feature, please configure your project for PHP 8.5+. Alternatively, remove the specific write visibility from this static property or make the property non-static."
                            ),
                        );
                }

                last_static = Some(modifier.span());
            }
            Modifier::Readonly(modifier) => {
                if !context.version.is_supported(Feature::ReadonlyProperties) {
                    context.report(
                        Issue::error("Readonly properties are only available in PHP 8.1 and above.").with_annotation(
                            Annotation::primary(modifier.span()).with_message("Readonly modifier used here."),
                        ),
                    );

                    continue;
                }

                if let Some(last_static) = last_static {
                    context.report(
                        Issue::error(format!(
                            "Static property `{class_like_name}::{first_variable_name}` cannot be readonly."
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span())
                                .with_message("`readonly` modifier cannot be used on static properties."),
                        )
                        .with_annotation(
                            Annotation::primary(last_static).with_message("Property is marked as static here."),
                        )
                        .with_annotation(
                            Annotation::secondary(first_variable.span())
                                .with_message(format!("Property `{first_variable_name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                if let Some(last_readonly) = last_readonly {
                    context.report(
                        Issue::error(format!(
                            "Property `{class_like_name}::{first_variable_name}` has multiple `readonly` modifiers."
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message("Duplicate `readonly` modifier."),
                        )
                        .with_annotation(
                            Annotation::secondary(last_readonly).with_message("Previous `readonly` modifier."),
                        )
                        .with_annotation(
                            Annotation::secondary(first_variable.span())
                                .with_message(format!("Property `{first_variable_name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                last_readonly = Some(modifier.span());
            }
            Modifier::Final(_) => {
                if let Some(last_final) = last_final {
                    context.report(
                        Issue::error("Property has multiple `final` modifiers.")
                            .with_annotation(
                                Annotation::primary(modifier.span()).with_message("Duplicate `final` modifier."),
                            )
                            .with_annotation(Annotation::primary(last_final).with_message("Previous `final` modifier."))
                            .with_annotation(
                                Annotation::secondary(first_variable.span())
                                    .with_message(format!("Property `{first_variable_name}` declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                            ),
                    );
                }

                last_final = Some(modifier.span());
            }
            Modifier::Private(_) | Modifier::Protected(_) | Modifier::Public(_) => {
                if let Some(last_visibility) = last_read_visibility {
                    context.report(
                        Issue::error(format!(
                            "Property `{class_like_name}::{first_variable_name}` has multiple visibility modifiers."
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message("Duplicate visibility modifier."),
                        )
                        .with_annotation(
                            Annotation::primary(last_visibility).with_message("Previous visibility modifier."),
                        )
                        .with_annotation(
                            Annotation::secondary(first_variable.span())
                                .with_message(format!("Property `{first_variable_name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                if matches!(modifier, Modifier::Private(_)) {
                    last_private = Some(modifier.span());
                }

                last_read_visibility = Some(modifier.span());
            }
            Modifier::PrivateSet(_) | Modifier::ProtectedSet(_) | Modifier::PublicSet(_) => {
                if !context.version.is_supported(Feature::AsymmetricVisibility) {
                    context.report(
                        Issue::error("Asymmetric visibility is only available in PHP 8.4 and above.").with_annotation(
                            Annotation::primary(modifier.span())
                                .with_message("Asymmetric visibility modifier used here."),
                        ),
                    );

                    continue;
                }

                if let Some(last_visibility) = last_write_visibility {
                    context.report(
                        Issue::error(format!(
                            "Property `{class_like_name}::{first_variable_name}` has multiple write visibility modifiers."
                        ))
                        .with_annotation(
                            Annotation::primary(modifier.span()).with_message("Duplicate write visibility modifier."),
                        )
                        .with_annotation(
                            Annotation::primary(last_visibility).with_message("Previous write visibility modifier."),
                        )
                        .with_annotation(
                            Annotation::secondary(first_variable.span())
                                .with_message(format!("Property `{first_variable_name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                if let Some(last_static) = last_static
                    && !context.version.is_supported(Feature::AsymmetricVisibilityForStaticProperties)
                {
                    context.report(
                            Issue::error(format!(
                                "Asymmetric visibility for static property `{class_like_name}::{first_variable_name}` is not available in your current PHP version, this feature was introduced in PHP 8.5.",
                            ))
                            .with_annotation(
                                Annotation::primary(modifier.span()).with_message("This write visibility modifier is used here"),
                            )
                            .with_annotation(
                                Annotation::secondary(last_static).with_message("On this static property"),
                            )
                            .with_annotation(
                                Annotation::secondary(first_variable.span()).with_message(format!("Static property `{first_variable_name}`")),
                            )
                            .with_note(
                                "PHP 8.4 introduced asymmetric visibility for properties, and PHP 8.5 extended this support to static properties."
                            )
                            .with_help(
                                "To use this feature, please configure your project for PHP 8.5+. Alternatively, remove the specific write visibility from this static property or make the property non-static."
                            ),
                        );
                }

                last_write_visibility = Some(modifier.span());
            }
        }
    }

    if class_like_is_readonly
        && last_readonly.is_none()
        && let Some(static_span) = last_static
    {
        context.report(
            Issue::error(format!("Readonly property `{class_like_name}::{first_variable_name}` cannot be static."))
                .with_annotation(
                    Annotation::primary(static_span)
                        .with_message("`static` modifier cannot be used on readonly properties."),
                )
                .with_annotation(
                    Annotation::secondary(first_variable.span())
                        .with_message(format!("Property `{first_variable_name}` declared here.")),
                )
                .with_annotation(Annotation::secondary(class_like_span).with_message(format!(
                    "{class_like_kind} `{class_like_fqcn}` is readonly, making all properties implicitly readonly."
                ))),
        );
    }

    if let (Some(abstract_span), Some(private_span)) = (last_abstract, last_private) {
        context.report(
            Issue::error(format!(
                "Property `{class_like_name}::{first_variable_name}` cannot be both abstract and private."
            ))
            .with_annotation(Annotation::primary(abstract_span).with_message("`abstract` modifier used here."))
            .with_annotation(Annotation::primary(private_span).with_message("`private` modifier used here."))
            .with_annotation(
                Annotation::secondary(first_variable.span())
                    .with_message(format!("Property `{first_variable_name}` declared here.")),
            )
            .with_annotation(
                Annotation::secondary(class_like_span)
                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
            )
            .with_help("Abstract properties must be visible to subclasses. Use `protected` or `public` instead."),
        );
    }

    if let (Some(abstract_span), Some(final_span)) = (last_abstract, last_final) {
        context.report(
            Issue::error(format!(
                "Property `{class_like_name}::{first_variable_name}` cannot be both abstract and final."
            ))
            .with_annotation(Annotation::primary(abstract_span).with_message("`abstract` modifier used here."))
            .with_annotation(Annotation::primary(final_span).with_message("`final` modifier used here."))
            .with_annotation(
                Annotation::secondary(first_variable.span())
                    .with_message(format!("Property `{first_variable_name}` declared here.")),
            )
            .with_annotation(
                Annotation::secondary(class_like_span)
                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
            ),
        );
    }

    if let (Some(final_span), Some(private_span)) = (last_final, last_private) {
        context.report(
            Issue::error(format!(
                "Property `{class_like_name}::{first_variable_name}` cannot be both final and private."
            ))
            .with_annotation(Annotation::primary(final_span).with_message("`final` modifier used here."))
            .with_annotation(Annotation::primary(private_span).with_message("`private` modifier used here."))
            .with_annotation(
                Annotation::secondary(first_variable.span())
                    .with_message(format!("Property `{first_variable_name}` declared here.")),
            )
            .with_annotation(
                Annotation::secondary(class_like_span)
                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
            )
            .with_help("Private properties cannot be overridden, so `final` is meaningless."),
        );
    }

    if class_like_is_interface && let Some(final_span) = last_final {
        context.report(
            Issue::error(format!("Property `{class_like_name}::{first_variable_name}` in interface cannot be final."))
                .with_annotation(Annotation::primary(final_span).with_message("`final` modifier used here."))
                .with_annotation(
                    Annotation::secondary(first_variable.span())
                        .with_message(format!("Property `{first_variable_name}` declared here.")),
                )
                .with_annotation(
                    Annotation::secondary(class_like_span)
                        .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                ),
        );
    }

    if let Some(var) = property.var()
        && let Some(first) = modifiers.first()
        && let Some(last) = modifiers.last()
    {
        context.report(
            Issue::error(format!("Var property `{class_like_name}::{first_variable_name}` cannot have modifiers."))
                .with_annotation(
                    Annotation::primary(first.span().join(last.span())).with_message("Modifiers used here."),
                )
                .with_annotation(Annotation::primary(var.span()).with_message("Property is marked as `var` here."))
                .with_annotation(
                    Annotation::secondary(first_variable.span())
                        .with_message(format!("Property `{first_variable_name}` declared here.")),
                )
                .with_annotation(
                    Annotation::secondary(class_like_span)
                        .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                )
                .with_help("Remove either the `var` keyword, or the modifiers.".to_string()),
        );
    }

    if let Some(hint) = property.hint() {
        if !context.version.is_supported(Feature::TypedProperties) {
            context.report(
                Issue::error("Typed properties are only available in PHP 7.4 and above.")
                    .with_annotation(Annotation::primary(hint.span()).with_message("Type hint used here."))
                    .with_help("Remove the type hint to make the code compatible with PHP 7.3 and earlier versions, or upgrade to PHP 7.4 or later."),
            );
        }

        if !context.version.is_supported(Feature::NativeUnionTypes) && hint.is_union() {
            context.report(
                Issue::error(
                    "Union type hints (e.g. `int|float`) are only available in PHP 8.0 and above.",
                )
                .with_annotation(Annotation::primary(hint.span()).with_message("Union type hint used here."))
                .with_note(
                    "Union type hints are only available in PHP 8.0 and above. Consider using a different approach.",
                ),
            );
        }

        if hint.is_bottom() || hint_type_mask(hint).0 & MAY_BE_CALLABLE != 0 {
            let hint_name = BytesDisplay(context.get_code_snippet(hint));
            context.report(
                Issue::error(format!(
                    "Property `{class_like_name}::{first_variable_name}` cannot have type `{hint_name}`."
                ))
                .with_annotation(
                    Annotation::primary(hint.span())
                        .with_message(format!("Type `{hint_name}` is not allowed on properties.")),
                )
                .with_annotation(
                    Annotation::secondary(first_variable.span())
                        .with_message(format!("Property `{first_variable_name}` declared here.")),
                )
                .with_annotation(
                    Annotation::secondary(class_like_span)
                        .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                ),
            );
        }
    } else if let Some(readonly) = last_readonly {
        context.report(
            Issue::error(format!(
                "Readonly property `{class_like_name}::{first_variable_name}` must have a type hint."
            ))
            .with_annotation(Annotation::primary(readonly).with_message("Property is marked as readonly here."))
            .with_annotation(
                Annotation::secondary(first_variable.span())
                    .with_message(format!("Property `{first_variable_name}` declared here.")),
            )
            .with_annotation(
                Annotation::secondary(class_like_span)
                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
            ),
        );
    } else if class_like_is_readonly {
        context.report(
            Issue::error(format!(
                "Readonly property `{class_like_name}::{first_variable_name}` must have a type hint."
            ))
            .with_annotation(
                Annotation::primary(first_variable.span())
                    .with_message(format!("Property `{first_variable_name}` declared here.")),
            )
            .with_annotation(Annotation::secondary(class_like_span).with_message(format!(
                "{class_like_kind} `{class_like_fqcn}` is readonly, making all properties implicitly readonly."
            ))),
        );
    } else if let Some(write_visibility) = modifiers.get_first_write_visibility()
        && context.version.is_supported(Feature::AsymmetricVisibility)
        && (last_static.is_none() || context.version.is_supported(Feature::AsymmetricVisibilityForStaticProperties))
    {
        context.report(
            Issue::error(format!(
                "Property `{class_like_name}::{first_variable_name}` with asymmetric visibility must have a type hint."
            ))
            .with_annotation(
                Annotation::primary(write_visibility.span()).with_message("Asymmetric visibility declared here."),
            )
            .with_annotation(
                Annotation::secondary(first_variable.span())
                    .with_message(format!("Property `{first_variable_name}` declared here.")),
            )
            .with_annotation(
                Annotation::secondary(class_like_span)
                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
            )
            .with_help("Add a type hint to the property, or remove the set visibility."),
        );
    }

    match &property {
        Property::Plain(plain_property) => {
            if !context.version.is_supported(Feature::AsymmetricVisibility)
                && let Some(write_visibility) = plain_property.modifiers.get_first_write_visibility()
            {
                context.report(
                    Issue::error("Asymmetric visibility is only available in PHP 8.4 and above.").with_annotation(
                        Annotation::primary(write_visibility.span()).with_message("Asymmetric visibility used here."),
                    ),
                );
            }

            for item in &plain_property.items {
                if let PropertyItem::Concrete(property_concrete_item) = &item {
                    let item_name = BytesDisplay(property_concrete_item.variable.name);

                    if !property_concrete_item.value.is_constant(&context.version, false) {
                        context.report(
                            Issue::error(format!(
                                "Property `{class_like_name}::{item_name}` value contains a non-constant expression."
                            ))
                            .with_annotation(
                                Annotation::primary(property_concrete_item.value.span())
                                    .with_message("This is a non-constant expression."),
                            )
                            .with_annotation(
                                Annotation::secondary(property_concrete_item.variable.span())
                                    .with_message(format!("Property `{item_name}` declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                            ),
                        );
                    }

                    if context.version.is_supported(Feature::ReadonlyPropertyDefaultValues) {
                        continue;
                    }

                    if let Some(readonly) = last_readonly {
                        context.report(
                            Issue::error(format!(
                                "Readonly property `{class_like_name}::{item_name}` cannot have a default value."
                            ))
                            .with_annotation(
                                Annotation::primary(property_concrete_item.value.span())
                                    .with_message("This is a default value."),
                            )
                            .with_annotation(Annotation::primary(readonly).with_message(format!(
                                "Property `{class_like_name}::{item_name}` is marked as readonly here."
                            )))
                            .with_annotation(
                                Annotation::secondary(property_concrete_item.variable.span())
                                    .with_message(format!("Property `{item_name}` is declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                            ),
                        );
                    } else if class_like_is_readonly {
                        context.report(
                            Issue::error(format!(
                                "Readonly property `{class_like_name}::{item_name}` cannot have a default value."
                            ))
                            .with_annotation(
                                Annotation::primary(property_concrete_item.value.span())
                                    .with_message("This is a default value."),
                            )
                            .with_annotation(
                                Annotation::secondary(property_concrete_item.variable.span())
                                    .with_message(format!("Property `{item_name}` is declared here.")),
                            )
                            .with_annotation(Annotation::secondary(class_like_span).with_message(format!(
                                "{class_like_kind} `{class_like_fqcn}` is readonly, making all properties implicitly readonly."
                            ))),
                        );
                    }
                }
            }
        }
        Property::Hooked(hooked_property) => {
            if !context.version.is_supported(Feature::PropertyHooks) {
                let issue = Issue::error("Hooked properties are only available in PHP 8.4 and above.").with_annotation(
                    Annotation::primary(hooked_property.span()).with_message("Hooked property declaration used here."),
                );

                context.report(issue);
            }

            let item_name = BytesDisplay(hooked_property.item.variable().name);

            if let Some(readonly) = last_readonly {
                context.report(
                    Issue::error(format!("Hooked property `{class_like_name}::{item_name}` cannot be readonly."))
                        .with_annotation(Annotation::primary(readonly).with_message(format!(
                            "Property `{class_like_name}::{item_name}` is marked as readonly here."
                        )))
                        .with_annotation(
                            Annotation::secondary(hooked_property.hook_list.span())
                                .with_message("Property hooks are defined here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                );
            } else if class_like_is_readonly {
                context.report(
                    Issue::error(format!("Hooked property `{class_like_name}::{item_name}` cannot be readonly."))
                        .with_annotation(
                            Annotation::primary(hooked_property.hook_list.span())
                                .with_message("Property hooks are defined here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` is readonly, making all properties implicitly readonly.")),
                        )
                        .with_note("Hooked properties cannot be readonly, but properties in readonly classes are implicitly readonly."),
                );
            }

            if let Some(r#static) = last_static {
                context.report(
                    Issue::error(format!("Hooked property `{class_like_name}::{item_name}` cannot be static."))
                        .with_annotation(Annotation::primary(r#static).with_message(format!(
                            "Property `{class_like_name}::{item_name}` is marked as static here."
                        )))
                        .with_annotation(
                            Annotation::secondary(hooked_property.hook_list.span())
                                .with_message("Property hooks are defined here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                );
            }

            if let Some(abstract_span) = last_abstract {
                let has_abstract_hook = hooked_property
                    .hook_list
                    .hooks
                    .iter()
                    .any(|hook| matches!(hook.body, PropertyHookBody::Abstract(_)));

                if !has_abstract_hook {
                    context.report(
                        Issue::error(format!(
                            "Abstract property `{class_like_name}::{item_name}` must specify at least one abstract hook."
                        ))
                        .with_annotation(
                            Annotation::primary(abstract_span).with_message("`abstract` modifier used here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.hook_list.span())
                                .with_message("All hooks have concrete bodies."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        )
                        .with_help("Remove the `abstract` modifier or replace hook bodies with semicolons."),
                    );
                }
            }

            // Check: empty hook list is not allowed
            if hooked_property.hook_list.hooks.is_empty() {
                context.report(
                    Issue::error(format!("Property `{class_like_name}::{item_name}` hook list must not be empty."))
                        .with_annotation(
                            Annotation::primary(hooked_property.hook_list.span()).with_message("Empty hook list here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        )
                        .with_help(
                            "Add at least one hook (`get` or `set`) to the property, or remove the hook braces.",
                        ),
                );
            }

            if hooked_property.hint.is_none()
                && let PropertyItem::Concrete(concrete_item) = &hooked_property.item
            {
                let has_concrete_get = hooked_property.hook_list.hooks.iter().any(|hook| {
                    hook.name.value.eq_ignore_ascii_case(b"get") && !matches!(hook.body, PropertyHookBody::Abstract(_))
                });
                let has_concrete_set = hooked_property.hook_list.hooks.iter().any(|hook| {
                    hook.name.value.eq_ignore_ascii_case(b"set") && !matches!(hook.body, PropertyHookBody::Abstract(_))
                });

                if has_concrete_get && has_concrete_set {
                    context.report(
                        Issue::error(format!(
                            "Cannot specify default value for virtual hooked property `{class_like_name}::{item_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(concrete_item.value.span())
                                .with_message("Default value specified here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.hook_list.span())
                                .with_message("Property has both get and set hooks with concrete implementations."),
                        )
                        .with_annotation(
                            Annotation::secondary(concrete_item.variable.span())
                                .with_message(format!("Property `{item_name}` has no type hint, making it virtual.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        )
                        .with_note("A virtual property has no backing store, so a default value cannot be stored.")
                        .with_help("Remove the default value, or add a type hint to make the property backed."),
                    );
                }
            }

            if !class_like_is_interface
                && !class_like_has_parent
                && let Some(write_visibility) = modifiers.get_first_write_visibility()
                && !matches!(
                    (modifiers.get_first_read_visibility(), write_visibility),
                    (None | Some(Modifier::Public(_)), Modifier::PublicSet(_))
                        | (Some(Modifier::Protected(_)), Modifier::ProtectedSet(_))
                        | (Some(Modifier::Private(_)), Modifier::PrivateSet(_))
                )
            {
                let hooks = &hooked_property.hook_list.hooks;
                let has_get = hooks.iter().any(|hook| hook.name.value.eq_ignore_ascii_case(b"get"));
                let has_set = hooks.iter().any(|hook| hook.name.value.eq_ignore_ascii_case(b"set"));
                let property_name = hooked_property.item.variable().name.trim_prefix(b"$");

                if has_get != has_set && !hooks_use_backing_value(hooks, property_name) {
                    let (kind, missing_hook) = if has_get { ("Get-only", "set") } else { ("Set-only", "get") };

                    context.report(
                        Issue::error(format!(
                            "{kind} virtual property `{class_like_name}::{item_name}` must not specify asymmetric visibility."
                        ))
                        .with_annotation(
                            Annotation::primary(write_visibility.span())
                                .with_message("Asymmetric visibility declared here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.hook_list.span())
                                .with_message(format!("No hook uses the backing value, and there is no `{missing_hook}` hook.")),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        )
                        .with_help(format!("Remove the set visibility, or add a `{missing_hook}` hook.")),
                    );
                }
            }

            let mut hook_names: Vec<(Vec<u8>, Span)> = vec![];
            for hook in &hooked_property.hook_list.hooks {
                let name = BytesDisplay(hook.name.value);
                let lowered_name = hook.name.value.to_ascii_lowercase();

                if context.version.is_supported(Feature::NoDiscardAttribute)
                    && !hook.attribute_lists.iter().flat_map(|attribute_list| attribute_list.attributes.iter()).any(
                        |attribute| {
                            context
                                .get_name(attribute.name.span().start)
                                .eq_ignore_ascii_case(b"DelayedTargetValidation")
                        },
                    )
                {
                    for attribute in
                        hook.attribute_lists.iter().flat_map(|attribute_list| attribute_list.attributes.iter())
                    {
                        if !context.get_name(attribute.name.span().start).eq_ignore_ascii_case(b"NoDiscard") {
                            continue;
                        }

                        context.report(
                            Issue::error(format!(
                                "Hook `{name}` for property `{class_like_name}::{item_name}` cannot be marked `#[\\NoDiscard]`."
                            ))
                            .with_annotation(
                                Annotation::primary(attribute.span()).with_message("`#[\\NoDiscard]` applied here."),
                            )
                            .with_annotation(
                                Annotation::secondary(hooked_property.item.variable().span())
                                    .with_message(format!("Property `{item_name}` is declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                            )
                            .with_help("Remove the `#[\\NoDiscard]` attribute."),
                        );
                    }
                }

                let invalid_modifiers: Vec<_> =
                    hook.modifiers.iter().filter(|m| !matches!(m, Modifier::Final(_))).collect();

                if let Some(first) = invalid_modifiers.first()
                    && let Some(last) = invalid_modifiers.last()
                {
                    context.report(
                        Issue::error(format!(
                            "Hook `{name}` for property `{class_like_name}::{item_name}` can only have `final` modifier."
                        ))
                        .with_annotation(
                            Annotation::primary(first.span().join(last.span())).with_message("Invalid hook modifier here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                let mut last_final: Option<Span> = None;
                for modifier in hook.modifiers.iter() {
                    if !matches!(modifier, Modifier::Final(_)) {
                        continue;
                    }

                    if let Some(last_final) = last_final {
                        context.report(
                            Issue::error(format!(
                                "Hook `{name}` for property `{class_like_name}::{item_name}` cannot have multiple `final` modifiers."
                            ))
                            .with_annotation(
                                Annotation::primary(modifier.span()).with_message("Duplicate `final` modifier."),
                            )
                            .with_annotation(
                                Annotation::secondary(last_final).with_message("Previous `final` modifier."),
                            )
                            .with_annotation(
                                Annotation::secondary(hooked_property.item.variable().span())
                                    .with_message(format!("Property `{item_name}` is declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                            ),
                        );
                    }

                    last_final = Some(modifier.span());
                }

                if let Some(private_modifier) = modifiers.get_private()
                    && let Some(final_modifier) = hook.modifiers.get_final()
                {
                    context.report(
                        Issue::error(format!(
                            "Hook `{name}` for property `{class_like_name}::{item_name}` cannot be both final and private."
                        ))
                        .with_annotation(
                            Annotation::primary(final_modifier.span()).with_message("`final` modifier used here."),
                        )
                        .with_annotation(
                            Annotation::secondary(private_modifier.span()).with_message("`private` modifier used here."),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        )
                        .with_help("Hooks of a private property cannot be overridden, so `final` is meaningless."),
                    );
                }

                let property_is_abstract = modifiers.contains_abstract();
                let hook_is_abstract = class_like_is_interface
                    || (property_is_abstract && matches!(hook.body, PropertyHookBody::Abstract(_)));

                if hook_is_abstract
                    && let Some(final_modifier) = hook.modifiers.iter().find(|m| matches!(m, Modifier::Final(_)))
                {
                    context.report(
                            Issue::error(format!(
                                "Hook `{name}` for property `{class_like_name}::{item_name}` cannot be both abstract and final."
                            ))
                            .with_annotation(
                                Annotation::primary(final_modifier.span()).with_message("`final` modifier used here."),
                            )
                            .with_annotation(
                                Annotation::secondary(hook.name.span())
                                    .with_message(format!("Hook `{name}` is declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(hooked_property.item.variable().span())
                                    .with_message(format!("Property `{item_name}` is declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                            )
                            .with_note(if class_like_is_interface {
                                "Interface property hooks are implicitly abstract."
                            } else {
                                "A hook without a body on an abstract property is abstract."
                            }),
                        );
                }

                if !class_like_is_interface
                    && !property_is_abstract
                    && let PropertyHookBody::Abstract(property_hook_abstract_body) = &hook.body
                {
                    context.report(
                        Issue::error(format!("Non-abstract property hook `{name}` must have a body."))
                            .with_annotation(
                                Annotation::primary(property_hook_abstract_body.span())
                                    .with_message("Abstract hook body here."),
                            )
                            .with_annotation(
                                Annotation::secondary(hook.name.span())
                                    .with_message(format!("Hook `{name}` is declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(hooked_property.item.variable().span())
                                    .with_message(format!("Property `{item_name}` is declared here.")),
                            )
                            .with_annotation(
                                Annotation::secondary(class_like_span)
                                    .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                            ),
                    );
                }

                if let PropertyHookBody::Concrete(PropertyHookConcreteBody::Block(block)) = &hook.body
                    && (lowered_name == b"set" || (lowered_name == b"get" && hooked_property.hint.is_some()))
                {
                    let is_set = lowered_name == b"set";
                    for r#return in mago_syntax::utils::find_returns_in_block(block) {
                        if is_set != r#return.value.is_some() {
                            continue;
                        }

                        let (message, help) = if is_set {
                            ("must not return a value", "Remove the return value.")
                        } else {
                            ("must return a value", "Return a value of the property type.")
                        };

                        context.report(
                            Issue::error(format!(
                                "Hook `{name}` of property `{class_like_name}::{item_name}` {message}."
                            ))
                            .with_annotation(Annotation::primary(r#return.span()))
                            .with_annotation(
                                Annotation::secondary(hook.name.span())
                                    .with_message(format!("Hook `{name}` is declared here.")),
                            )
                            .with_help(help),
                        );
                    }
                }

                if let Some(parameter_list) = &hook.parameter_list {
                    check_for_promoted_properties_outside_constructor(parameter_list, context);

                    match lowered_name.as_slice() {
                        b"set" => {
                            if let [first_parameter] = parameter_list.parameters.as_slice() {
                                let first_parameter_name = BytesDisplay(first_parameter.variable.name);

                                let property_has_type = hooked_property.hint.is_some();

                                if !property_has_type && let Some(param_hint) = first_parameter.hint.as_ref() {
                                    context.report(
                                        Issue::error(format!(
                                            "Type of parameter `{first_parameter_name}` of hook `{class_like_name}::{item_name}::{name}` must be compatible with property type."
                                        ))
                                        .with_annotation(
                                            Annotation::primary(param_hint.span()).with_message(
                                                "Parameter has a type hint, but property has no type.",
                                            ),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hooked_property.item.variable().span())
                                                .with_message(format!("Property `{item_name}` has no type hint.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hook.name.span())
                                                .with_message(format!("Hook `{name}` is declared here.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(class_like_span).with_message(format!(
                                                "{class_like_kind} `{class_like_fqcn}` defined here."
                                            )),
                                        )
                                        .with_help("Remove the type hint from the set hook parameter, or add a type to the property."),
                                    );
                                }

                                if property_has_type
                                    && first_parameter.hint.is_none()
                                    && let Some(property_hint) = hooked_property.hint.as_ref()
                                {
                                    context.report(
                                        Issue::error(format!(
                                            "Type of parameter `{first_parameter_name}` of hook `{class_like_name}::{item_name}::{name}` must be compatible with property type."
                                        ))
                                        .with_annotation(
                                            Annotation::primary(first_parameter.variable.span()).with_message(
                                                "Parameter has no type hint.",
                                            ),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(property_hint.span())
                                                .with_message(format!("Property `{item_name}` has type.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hook.name.span())
                                                .with_message(format!("Hook `{name}` is declared here.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(class_like_span).with_message(format!(
                                                "{class_like_kind} `{class_like_fqcn}` defined here."
                                            )),
                                        )
                                        .with_help("Add a type hint to the set hook parameter that is compatible with the property type."),
                                    );
                                }

                                if let Some(ellipsis) = first_parameter.ellipsis {
                                    context.report(
                                        Issue::error(format!(
                                            "Parameter `{first_parameter_name}` of hook `{class_like_name}::{item_name}::{name}` must not be variadic."
                                        ))
                                        .with_annotation(Annotation::primary(ellipsis.span()).with_message(format!(
                                            "Parameter `{first_parameter_name}` is marked as variadic here."
                                        )))
                                        .with_annotation(
                                            Annotation::secondary(first_parameter.variable.span()).with_message(
                                                format!("Parameter `{first_parameter_name}` declared here."),
                                            ),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hook.name.span())
                                                .with_message(format!("Hook `{name}` is declared here.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hooked_property.item.variable().span())
                                                .with_message(format!("Property `{item_name}` is declared here.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(class_like_span).with_message(format!(
                                                "{class_like_kind} `{class_like_fqcn}` defined here."
                                            )),
                                        ),
                                    );
                                }

                                if let Some(ampersand) = first_parameter.ampersand {
                                    context.report(
                                        Issue::error(format!(
                                            "Parameter `{first_parameter_name}` of hook `{class_like_name}::{item_name}::{name}` must not be pass-by-reference."
                                        ))
                                        .with_annotation(Annotation::primary(ampersand.span()).with_message(format!(
                                            "Parameter `{first_parameter_name}` is marked as pass-by-reference here."
                                        )))
                                        .with_annotation(
                                            Annotation::secondary(first_parameter.variable.span()).with_message(
                                                format!("Parameter `{first_parameter_name}` declared here."),
                                            ),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hook.name.span())
                                                .with_message(format!("Hook `{name}` is declared here.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hooked_property.item.variable().span())
                                                .with_message(format!("Property `{item_name}` is declared here.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(class_like_span).with_message(format!(
                                                "{class_like_kind} `{class_like_fqcn}` defined here."
                                            )),
                                        ),
                                    );
                                }

                                if let Some(default_value) = &first_parameter.default_value {
                                    context.report(
                                        Issue::error(format!(
                                            "Parameter `{first_parameter_name}` of hook `{class_like_name}::{item_name}::{name}` must not have a default value."
                                        ))
                                        .with_annotation(Annotation::primary(default_value.span()))
                                        .with_annotation(
                                            Annotation::secondary(first_parameter.variable.span()).with_message(
                                                format!("Parameter `{first_parameter_name}` declared here."),
                                            ),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hook.name.span())
                                                .with_message(format!("Hook `{name}` is declared here.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(hooked_property.item.variable().span())
                                                .with_message(format!("Property `{item_name}` is declared here.")),
                                        )
                                        .with_annotation(
                                            Annotation::secondary(class_like_span).with_message(format!(
                                                "{class_like_kind} `{class_like_fqcn}` defined here."
                                            )),
                                        ),
                                    );
                                }
                            } else {
                                context.report(
                                    Issue::error(format!(
                                        "Hook `{}` of property `{}::{}` must accept exactly one parameter, found {}.",
                                        name,
                                        class_like_name,
                                        item_name,
                                        parameter_list.parameters.len()
                                    ))
                                    .with_annotation(
                                        Annotation::primary(parameter_list.span())
                                            .with_message("Parameters are defined here."),
                                    )
                                    .with_annotation(
                                        Annotation::secondary(hook.name.span())
                                            .with_message(format!("Hook `{name}` is declared here.")),
                                    )
                                    .with_annotation(
                                        Annotation::secondary(hooked_property.item.variable().span())
                                            .with_message(format!("Property `{item_name}` is declared here.")),
                                    )
                                    .with_annotation(
                                        Annotation::secondary(class_like_span).with_message(format!(
                                            "{class_like_kind} `{class_like_fqcn}` defined here."
                                        )),
                                    ),
                                );
                            }
                        }
                        b"get" => {
                            context.report(
                                Issue::error(format!(
                                    "Hook `{name}` of property `{class_like_name}::{item_name}` must not have a parameters list."
                                ))
                                .with_annotation(
                                    Annotation::primary(parameter_list.span())
                                        .with_message("Parameters are defined here."),
                                )
                                .with_annotation(
                                    Annotation::secondary(hook.name.span())
                                        .with_message(format!("Hook `{name}` is declared here.")),
                                )
                                .with_annotation(
                                    Annotation::secondary(hooked_property.item.variable().span())
                                        .with_message(format!("Property `{item_name}` is declared here.")),
                                )
                                .with_annotation(
                                    Annotation::secondary(class_like_span).with_message(format!(
                                        "{class_like_kind} `{class_like_fqcn}` defined here."
                                    )),
                                ),
                            );
                        }
                        _ => {}
                    }
                }

                if !lowered_name.as_slice().eq(b"set") && !lowered_name.as_slice().eq(b"get") {
                    context.report(
                        Issue::error(format!(
                            "Hooked property `{class_like_name}::{item_name}` contains an unknown hook `{name}`, expected `set` or `get`."
                        ))
                        .with_annotation(
                            Annotation::primary(hook.name.span())
                                .with_message(format!("Hook `{name}` declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                }

                if let Some((_, previous_span)) = hook_names.iter().find(|(previous, _)| previous.eq(&lowered_name)) {
                    context.report(
                        Issue::error(format!(
                            "Hook `{name}` has already been defined for property `{class_like_name}::{item_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(hook.name.span()).with_message(format!("Duplicate hook `{name}`.")),
                        )
                        .with_annotation(
                            Annotation::secondary(*previous_span)
                                .with_message(format!("Previous declaration of hook `{previous_span}`")),
                        )
                        .with_annotation(
                            Annotation::secondary(hooked_property.item.variable().span())
                                .with_message(format!("Property `{item_name}` is declared here.")),
                        )
                        .with_annotation(
                            Annotation::secondary(class_like_span)
                                .with_message(format!("{class_like_kind} `{class_like_fqcn}` defined here.")),
                        ),
                    );
                } else {
                    hook_names.push((lowered_name, hook.name.span()));
                }
            }
        }
    }
}

fn hooks_use_backing_value(hooks: &Sequence<'_, PropertyHook<'_>>, property_name: &[u8]) -> bool {
    struct BackingValueWalker<'name> {
        property_name: &'name [u8],
    }

    impl BackingValueWalker<'_> {
        fn is_backing_value(&self, object: &Expression<'_>, property: &ClassLikeMemberSelector<'_>) -> bool {
            let is_this = match object {
                Expression::Variable(Variable::Direct(variable)) => variable.name == b"$this",
                Expression::Variable(Variable::Indirect(variable)) => matches!(
                    variable.expression,
                    Expression::Literal(Literal::String(string)) if string.value == Some(b"this".as_slice())
                ),
                _ => false,
            };

            if !is_this {
                return false;
            }

            match property {
                ClassLikeMemberSelector::Identifier(identifier) => identifier.value == self.property_name,
                ClassLikeMemberSelector::Expression(selector) => matches!(
                    selector.expression,
                    Expression::Literal(Literal::String(string)) if string.value == Some(self.property_name)
                ),
                _ => false,
            }
        }
    }

    impl<'ast, 'arena> Walker<'ast, 'arena, bool> for BackingValueWalker<'_> {
        fn walk_in_property_access(&self, property_access: &'ast PropertyAccess<'arena>, found: &mut bool) {
            *found |= self.is_backing_value(property_access.object, &property_access.property);
        }

        fn walk_in_null_safe_property_access(
            &self,
            null_safe_property_access: &'ast NullSafePropertyAccess<'arena>,
            found: &mut bool,
        ) {
            *found |= self.is_backing_value(null_safe_property_access.object, &null_safe_property_access.property);
        }

        fn walk_function(&self, _: &'ast Function<'arena>, _: &mut bool) {}

        fn walk_closure(&self, _: &'ast Closure<'arena>, _: &mut bool) {}

        fn walk_arrow_function(&self, _: &'ast ArrowFunction<'arena>, _: &mut bool) {}

        fn walk_anonymous_class(&self, anonymous_class: &'ast AnonymousClass<'arena>, found: &mut bool) {
            if let Some(argument_list) = &anonymous_class.argument_list {
                self.walk_partial_argument_list(argument_list, found);
            }
        }
    }

    let walker = BackingValueWalker { property_name };

    hooks.iter().any(|hook| {
        if hook.name.value.eq_ignore_ascii_case(b"set")
            && matches!(hook.body, PropertyHookBody::Concrete(PropertyHookConcreteBody::Expression(_)))
        {
            return true;
        }

        let mut found = false;
        walker.walk_property_hook_body(&hook.body, &mut found);

        found
    })
}
