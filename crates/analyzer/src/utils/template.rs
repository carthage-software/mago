use std::sync::Arc;

use foldhash::HashMap;
use foldhash::fast::RandomState;
use indexmap::IndexMap;
use mago_allocator::Arena;

use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::class_like::TemplateTypes;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::alias::TAlias;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::template::GenericTemplate;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::template::variance::Variance;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::Span;
use mago_word::Word;
use mago_word::WordMap;

use crate::code::IssueCode;
use crate::context::Context;

pub fn check_template_arguments<A>(context: &mut Context<'_, '_, A>, root: TypeRef<'_>, span: Span)
where
    A: Arena,
{
    let mut nodes = vec![root];
    while let Some(node) = nodes.pop() {
        match node {
            TypeRef::Union(union) => union.append_child_nodes(&mut nodes),
            TypeRef::Atomic(TAtomic::GenericParameter(_)) => {}
            TypeRef::Atomic(TAtomic::Conditional(conditional))
                if let [TAtomic::GenericParameter(parameter)] = conditional.subject.types.as_ref() =>
            {
                let (holds, fails) = if conditional.negated {
                    (&conditional.otherwise, &conditional.then)
                } else {
                    (&conditional.then, &conditional.otherwise)
                };

                let mut bounds = TemplateResult::default();
                bounds.add_lower_bound(
                    parameter.parameter_name,
                    parameter.defining_entity,
                    wrap_atomic(TAtomic::GenericParameter(TGenericParameter {
                        constraint: Arc::clone(&conditional.target),
                        ..parameter.clone()
                    })),
                );

                let holds = inferred_type_replacer::replace(holds, &bounds, context.codebase);
                check_template_arguments(context, TypeRef::Union(&holds), span);
                nodes.push(TypeRef::Union(fails));
            }
            TypeRef::Atomic(atomic) => {
                match atomic {
                    TAtomic::Object(TObject::Named(named)) => check_named_template_arguments(context, named, span),
                    TAtomic::Alias(alias) => check_alias_arguments(context, alias, span),
                    _ => {}
                }

                atomic.append_child_nodes(&mut nodes);
            }
        }
    }
}

pub fn check_template_definitions<A>(context: &mut Context<'_, '_, A>, templates: &TemplateTypes, span: Span)
where
    A: Arena,
{
    for template in templates.values() {
        if let GenericParent::FunctionLike(id) = template.defining_entity
            && context
                .codebase
                .function_likes
                .get(&id)
                .is_some_and(|metadata| metadata.name_span.unwrap_or(metadata.span) != span)
        {
            continue;
        }

        check_template_arguments(context, TypeRef::Union(&template.constraint), span);

        if let Some(default) = &template.default {
            check_template_arguments(context, TypeRef::Union(default), span);
        }
    }
}

fn check_named_template_arguments<A>(context: &mut Context<'_, '_, A>, named: &TNamedObject, span: Span)
where
    A: Arena,
{
    let Some(arguments) = named.get_type_parameters() else {
        return;
    };

    let Some(metadata) = context.codebase.get_class_like_by_name(named.name) else {
        return;
    };

    check_arguments(
        context,
        metadata.original_name,
        &metadata.template_types,
        metadata.name_span.unwrap_or(metadata.span),
        arguments,
        named.variances.as_deref().map(Vec::as_slice),
        metadata.name,
        span,
    );
}

fn check_alias_arguments<A>(context: &mut Context<'_, '_, A>, alias: &TAlias, span: Span)
where
    A: Arena,
{
    let Some((class_like, name)) = alias.get_declaration(context.codebase) else {
        return;
    };

    let templates = class_like.type_alias_templates.get(&name);
    let (Some(declaration), true) =
        (class_like.type_aliases.get(&name), templates.is_some() || alias.get_parameters().is_some())
    else {
        return;
    };

    check_arguments(
        context,
        name,
        templates.unwrap_or(&TemplateTypes::default()),
        declaration.span,
        alias.get_parameters().unwrap_or_default(),
        None,
        class_like.name,
        span,
    );
}

fn check_arguments<A>(
    context: &mut Context<'_, '_, A>,
    name: Word,
    templates: &TemplateTypes,
    definition_span: Span,
    arguments: &[TUnion],
    variances: Option<&[Variance]>,
    declaring_class: Word,
    span: Span,
) where
    A: Arena,
{
    let expected = templates.len();
    let required = templates.values().rposition(|template| template.default.is_none()).map_or(0, |i| i + 1);
    let actual = arguments.len();

    if actual < required || actual > expected {
        let (code, message) = if actual < required {
            (
                IssueCode::MissingTemplateParameter,
                format!("Too few template arguments for `{name}`: expected at least {required}, but found {actual}."),
            )
        } else {
            (
                IssueCode::ExcessTemplateParameter,
                format!("Too many template arguments for `{name}`: expected {expected}, but found {actual}."),
            )
        };

        context.collector.report_with_code(
            code,
            Issue::error(message)
                .with_annotation(Annotation::primary(span).with_message("Check the template arguments in this type"))
                .with_annotation(
                    Annotation::secondary(definition_span)
                        .with_message(format!("`{name}` defines {expected} template parameters")),
                ),
        );
    }

    let mut replacements = None;
    for (i, (argument, (template_name, template))) in arguments.iter().zip(templates).enumerate() {
        let argument_is_the_template = matches!(argument.types.as_ref(), [TAtomic::GenericParameter(parameter)]
            if parameter.parameter_name == *template_name && parameter.defining_entity == template.defining_entity);

        if template.constraint.is_mixed()
            || argument_is_the_template
            || argument.from_template_fallback()
            || variances.and_then(|variances| variances.get(i)).is_some_and(|v| v.is_bivariant())
        {
            continue;
        }

        let mut constraint = if template.constraint.has_template_types() {
            // The arguments go in as they are: a template argument (`Pair<T, Closure(T): void>`)
            // stands for itself, not for its bound.
            let replacements = replacements.get_or_insert_with(|| {
                let lower_bounds = templates
                    .iter()
                    .zip(arguments)
                    .map(|((name, template), argument)| {
                        (*name, HashMap::from_iter([(template.defining_entity, argument.clone())]))
                    })
                    .collect();

                TemplateResult::new(IndexMap::default(), lower_bounds)
            });

            inferred_type_replacer::replace(&template.constraint, replacements, context.codebase)
        } else {
            template.constraint.clone()
        };

        let options = TypeExpansionOptions { self_class: Some(declaring_class), ..Default::default() };
        expander::expand_union(context.codebase, &mut constraint, &options);

        let mut argument = argument.clone();
        expander::expand_union(context.codebase, &mut argument, &options);

        if !union_comparator::is_contained(context.codebase, &argument, &constraint) {
            context.collector.report_with_code(
                IssueCode::InvalidTemplateParameter,
                Issue::error(format!("Template argument for `{name}` does not satisfy its constraint."))
                    .with_annotation(Annotation::primary(span).with_message(format!(
                        "Type `{}` is not compatible with `{}` for template `{template_name}`",
                        argument.get_id(),
                        constraint.get_id(),
                    )))
                    .with_annotation(
                        Annotation::secondary(definition_span)
                            .with_message(format!("`{name}` declares template `{template_name}` here")),
                    ),
            );
        }
    }
}

/// Type alias for template lower bounds - maps parameter names to their bounds per defining entity.
pub type TemplateLowerBounds = HashMap<Word, HashMap<GenericParent, TUnion>>;

/// Resolves and expands template types applicable to a class member (method or property)
/// within a specific call context.
///
/// This function determines the concrete types for template parameters defined either
/// directly on the member (`existing_template_types`) or on its declaring class.
/// It considers the context of the call (`calling_class_meta`) and how the calling
/// class might extend the declaring class (`template_extended_parameters`), merging these
/// with any template arguments already resolved at the class level (`class_template_parameters`).
///
/// It handles template resolution through inheritance chains using `get_generic_parameter_for_offset`.
/// Finally, it expands the resolved types using `expander::expand_union` to resolve
/// types like `self`, `static`, etc., within the final template type definitions.
///
/// # Arguments
/// * `context` - The analysis context, providing codebase metadata.
/// * `declaring_class_meta` - Metadata of the class where the member is originally declared.
/// * `appearing_class_name` - The name of the class through which the member is being accessed (might differ from declaring class due to inheritance). Used for `self::` resolution during final expansion.
/// * `calling_class_meta` - Metadata of the class context from which the call originates (`$this` or `static::class`). Used for `static::` resolution.
/// * `existing_template_types` - Template types defined directly on the function/method itself (e.g., `@template TMethod`). These take precedence.
/// * `class_template_parameters` - Concrete types already resolved for the *class's* template parameters in the current context (e.g., if analyzing `$obj` of type `Vec<int>`, this map would contain `TValue => int`).
///
/// # Returns
///
/// An `IndexMap` where keys are template parameter names (`str`) and values are
/// `HashMap`s mapping the defining entity (`GenericParent` - class or function) to the
/// fully resolved and expanded `TUnion` for that template parameter in this specific context.
pub fn get_template_types_for_class_member<A>(
    context: &Context<'_, '_, A>,
    declaring_class_meta: Option<&ClassLikeMetadata>,
    appearing_class_name: Option<Word>,
    calling_class_meta: Option<&ClassLikeMetadata>,
    existing_template_types: &TemplateTypes,
    class_template_parameters: &IndexMap<Word, Vec<GenericTemplate>, RandomState>,
) -> TemplateLowerBounds
where
    A: Arena,
{
    let codebase = context.codebase;

    // Convert existing_template_types to internal Vec-based format for accumulation
    let mut template_types: IndexMap<Word, Vec<GenericTemplate>, RandomState> =
        existing_template_types.iter().map(|(name, template)| (*name, vec![template.clone()])).collect();

    if let Some(declaring_class_meta) = declaring_class_meta {
        let declaring_class_name = declaring_class_meta.name;

        if let Some(calling_meta) = calling_class_meta
            && calling_meta.name != declaring_class_name
            && !calling_meta.template_extended_parameters.is_empty()
        {
            let calling_template_extended = &calling_meta.template_extended_parameters;

            for (extended_class_name, type_map) in calling_template_extended {
                if extended_class_name == &declaring_class_name {
                    for (template_name, provided_type_arc) in type_map {
                        let resolved_type = if provided_type_arc.has_template_types() {
                            let mut resolved_union = None;
                            for atomic_type in provided_type_arc.types.as_ref() {
                                let resolved_atomic_type_union = if let TAtomic::GenericParameter(TGenericParameter {
                                    defining_entity: GenericParent::ClassLike(defining_entity),
                                    parameter_name,
                                    ..
                                }) = atomic_type
                                {
                                    let mut combined_parameters = class_template_parameters.clone();
                                    combined_parameters.extend(template_types.clone());

                                    get_generic_parameter_for_offset(
                                        *defining_entity,
                                        *parameter_name,
                                        calling_template_extended,
                                        &combined_parameters.into_iter().collect::<WordMap<_>>(),
                                    )
                                    .unwrap_or_else(get_mixed)
                                } else {
                                    wrap_atomic(atomic_type.clone())
                                };

                                resolved_union = Some(add_optional_union_type(
                                    resolved_atomic_type_union,
                                    resolved_union.as_ref(),
                                    codebase,
                                ));
                            }

                            resolved_union.unwrap_or_else(get_mixed)
                        } else {
                            provided_type_arc.clone()
                        };

                        template_types
                            .entry(*template_name)
                            .or_default()
                            .push(GenericTemplate::new(GenericParent::ClassLike(declaring_class_name), resolved_type));
                    }
                }
            }
        } else if !declaring_class_meta.template_types.is_empty() {
            for (template_name, template) in &declaring_class_meta.template_types {
                let concrete_type = class_template_parameters.get(template_name).and_then(|parameters| {
                    parameters
                        .iter()
                        .find(|t| t.defining_entity == template.defining_entity)
                        .map(|t| t.constraint.clone())
                });

                let resolved_type = concrete_type.unwrap_or_else(|| template.constraint.clone());

                template_types
                    .entry(*template_name)
                    .or_default()
                    .push(GenericTemplate::new(template.defining_entity, resolved_type));
            }
        }
    }

    let mut expanded_template_types: TemplateLowerBounds = HashMap::default();
    for (template_name, type_map_vec) in template_types {
        let final_map_entry: &mut HashMap<GenericParent, TUnion> =
            expanded_template_types.entry(template_name).or_default();

        for GenericTemplate { defining_entity: template_source, constraint: mut template_type, .. } in type_map_vec {
            expander::expand_union(
                codebase,
                &mut template_type,
                &TypeExpansionOptions {
                    self_class: appearing_class_name,
                    static_class_type: if let Some(calling_meta) = calling_class_meta {
                        StaticClassType::Name(calling_meta.name)
                    } else {
                        StaticClassType::None
                    },
                    function_is_final: calling_class_meta.is_some_and(|m| m.flags.is_final()),
                    ..Default::default()
                },
            );

            final_map_entry.insert(template_source, template_type);
        }
    }

    expanded_template_types
}

/// Recursively resolves the concrete type for a specific template parameter within a class hierarchy.
///
/// This function traces template parameter substitutions through class extensions. For example,
/// if `ClassC`<U> extends `ClassB`<U>, and `ClassB`<T> extends `ClassA`<T>, calling this function
/// to find the type for `T` in the context of `ClassC<int>` would first look up `T` in `ClassB`'s
/// context (finding `U`), and then recursively look up `U` in `ClassC`'s context, ultimately
/// resolving to `int`.
///
/// # Returns
///
/// The resolved type for the template parameter, or `None` if no type was inferred.
pub fn get_generic_parameter_for_offset(
    class_like_name: Word,
    template_name: Word,
    template_extended_parameters: &WordMap<IndexMap<Word, TUnion, RandomState>>,
    found_generic_parameters: &WordMap<Vec<GenericTemplate>>,
) -> Option<TUnion> {
    if let Some(result_map) = found_generic_parameters.get(&template_name)
        && let Some(found_parameter_type) = result_map
            .iter()
            .find(|t| t.defining_entity == GenericParent::ClassLike(class_like_name))
            .map(|t| &t.constraint)
    {
        return Some(found_parameter_type.clone());
    }

    for (extending_class_name, type_map) in template_extended_parameters {
        for (extended_template_name, extended_type_union) in type_map {
            for extended_atomic_type in extended_type_union.types.as_ref() {
                if let TAtomic::GenericParameter(TGenericParameter {
                    parameter_name: current_parameter_name,
                    defining_entity: GenericParent::ClassLike(current_defining_class),
                    ..
                }) = extended_atomic_type
                    && *current_parameter_name == template_name
                    && *current_defining_class == class_like_name
                    && let Some(found_parameter_type) = get_generic_parameter_for_offset(
                        *extending_class_name,
                        *extended_template_name,
                        template_extended_parameters,
                        found_generic_parameters,
                    )
                {
                    return Some(found_parameter_type);
                }
            }
        }
    }

    None
}

/// The type a template argument stands for: each template in `union` replaced by its bound.
pub(crate) fn with_template_bounds(union: &TUnion) -> std::borrow::Cow<'_, TUnion> {
    if !union.types.iter().any(|atomic| matches!(atomic, TAtomic::GenericParameter(_))) {
        return std::borrow::Cow::Borrowed(union);
    }

    let mut types = Vec::with_capacity(union.types.len());
    for atomic in union.types.iter() {
        match atomic {
            TAtomic::GenericParameter(parameter) => {
                types.extend(with_template_bounds(&parameter.constraint).types.iter().cloned());
            }
            atomic => types.push(atomic.clone()),
        }
    }

    std::borrow::Cow::Owned(TUnion::from_vec(types))
}
