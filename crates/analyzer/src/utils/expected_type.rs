use std::borrow::Cow;
use std::sync::Arc;

use mago_allocator::Arena;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator::is_contained_by;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::get_iterable_value_parameter;
use mago_codex::ttype::get_specialized_template_type;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::template::variance::Variance;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_syntax::cst::Access;
use mago_syntax::cst::Argument;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Instantiation;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::expression::assignment::PropertyWriteKind;
use crate::invocation::arguments::expected_item_type;
use crate::invocation::arguments::literal_array_key;
use crate::resolver::property::localize_property_type;
use crate::resolver::property::resolve_declared_property;
use crate::utils::docblock::get_type_from_var_docblock;
use crate::utils::expression::array::ArrayTarget;

pub(crate) fn infer_for_expected_type<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    expression: &Expression<'_>,
    expected: &TUnion,
) -> Option<TUnion>
where
    A: Arena,
{
    if !creates_object(expression) {
        return None;
    }

    adapt(context, artifacts, expression, expected).filter(|adapted| fits(context, adapted, expected))
}

pub(crate) fn infer_written_property_type<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    source: &Expression<'_>,
    write_kind: PropertyWriteKind,
    property_type: &TUnion,
) -> Option<TUnion>
where
    A: Arena,
{
    match write_kind {
        PropertyWriteKind::Direct => infer_for_expected_type(context, artifacts, source, property_type),
        PropertyWriteKind::Coalesce => infer_for_expected_type(context, artifacts, source, property_type)
            .map(|written| add_optional_union_type(property_type.to_non_nullable(), Some(&written), context.codebase)),
        _ => None,
    }
}

pub(crate) fn infer_written_item_type<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    source: &Expression<'_>,
    root_type: &TUnion,
    targets: &[ArrayTarget<'_, '_>],
) -> Option<TUnion>
where
    A: Arena,
{
    if !creates_object(source) {
        return None;
    }

    let mut expected = root_type.clone();
    for target in targets.iter().rev() {
        expected = target
            .get_index()
            .and_then(literal_array_key)
            .and_then(|key| expected_item_type(context, &expected, &key))
            .or_else(|| {
                expected.types.iter().find_map(|atomic| get_iterable_value_parameter(atomic, context.codebase))
            })?;
    }

    infer_for_expected_type(context, artifacts, source, &expected)
}

pub(crate) fn get_written_type<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    target: &Expression<'_>,
) -> Option<TUnion>
where
    A: Arena,
{
    if let Expression::Variable(Variable::Direct(variable)) = target.unparenthesized() {
        return get_type_from_var_docblock(context, block_context, artifacts, Some(variable.name), true)
            .map(|(variable_type, _)| variable_type);
    }

    get_declared_type(context, block_context, target)
}

fn get_declared_type<A>(
    context: &Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    target: &Expression<'_>,
) -> Option<TUnion>
where
    A: Arena,
{
    match target.unparenthesized() {
        Expression::ArrayAccess(access) => {
            let array_type = get_declared_type(context, block_context, access.array)?;

            literal_array_key(access.index)
                .and_then(|key| expected_item_type(context, &array_type, &key))
                .or_else(|| get_value_type(context, &array_type))
        }
        Expression::ArrayAppend(append) => {
            get_value_type(context, &get_declared_type(context, block_context, append.array)?)
        }
        Expression::Access(Access::Property(access)) => {
            let ClassLikeMemberSelector::Identifier(property) = &access.property else {
                return None;
            };

            let object_type = match access.object.unparenthesized() {
                Expression::Variable(Variable::Direct(variable)) => {
                    Cow::Borrowed(block_context.locals.get(&word(variable.name))?.as_ref())
                }
                object => Cow::Owned(get_declared_type(context, block_context, object)?),
            };

            let property_name = concat_word!(b"$", property.value);
            let mut property_type = None;
            for atomic in object_type.types.iter() {
                if let TAtomic::Object(TObject::Named(object)) = atomic
                    && let Some(declared_type) =
                        get_declared_property_type(context, block_context, object, property_name)
                {
                    property_type =
                        Some(add_optional_union_type(declared_type, property_type.as_ref(), context.codebase));
                }
            }

            property_type
        }
        Expression::Access(Access::StaticProperty(access)) => {
            let Variable::Direct(property) = &access.property else {
                return None;
            };

            let scope = block_context.scope.get_class_like();
            let class = match access.class {
                Expression::Identifier(identifier) => word(context.resolved_names.get(identifier)),
                Expression::Self_(_) | Expression::Static(_) => scope?.name,
                Expression::Parent(_) => scope?.direct_parent_class?,
                _ => return None,
            };

            get_declared_property_type(context, block_context, &TNamedObject::new(class), word(property.name))
        }
        _ => None,
    }
}

fn get_value_type<A>(context: &Context<'_, '_, A>, array_type: &TUnion) -> Option<TUnion>
where
    A: Arena,
{
    array_type.types.iter().find_map(|atomic| get_iterable_value_parameter(atomic, context.codebase))
}

fn get_declared_property_type<A>(
    context: &Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    object: &TNamedObject,
    property_name: Word,
) -> Option<TUnion>
where
    A: Arena,
{
    let class = context.codebase.get_class_like(object.name.as_bytes())?;
    let property = resolve_declared_property(
        context.codebase,
        class,
        property_name,
        true,
        block_context.scope.get_class_like_name(),
    )?;

    let mut property_type = localize_property_type(
        context,
        &property.declared_type_for(context.codebase, true),
        object.type_parameters.as_deref().unwrap_or_default(),
        class,
        property.declaring_class,
    );

    expander::expand_union(
        context.codebase,
        &mut property_type,
        &TypeExpansionOptions {
            self_class: Some(property.declaring_class.name),
            static_class_type: StaticClassType::Object(TObject::Named(object.clone())),
            ..Default::default()
        },
    );

    Some(property_type)
}

pub(crate) fn creates_object(expression: &Expression<'_>) -> bool {
    match expression.unparenthesized() {
        Expression::Instantiation(_) => true,
        Expression::Array(array) => array.elements.iter().filter_map(ArrayElement::get_value).any(creates_object),
        Expression::LegacyArray(array) => array.elements.iter().filter_map(ArrayElement::get_value).any(creates_object),
        Expression::Conditional(conditional) => {
            conditional.then.is_some_and(creates_object) || creates_object(conditional.r#else)
        }
        Expression::Binary(binary) => binary.operator.is_null_coalesce() && creates_object(binary.rhs),
        Expression::Match(r#match) => r#match.arms.iter().any(|arm| creates_object(arm.expression())),
        _ => false,
    }
}

fn fits<A>(context: &Context<'_, '_, A>, input: &TUnion, container: &TUnion) -> bool
where
    A: Arena,
{
    is_contained_by(
        context.codebase,
        input,
        container,
        input.ignore_nullable_issues(),
        input.ignore_falsable_issues(),
        false,
        &mut ComparisonResult::new(),
    )
}

fn fits_parameter<A>(context: &Context<'_, '_, A>, input: &TUnion, parameter_type: &TUnion) -> bool
where
    A: Arena,
{
    if !fits(context, input, parameter_type) {
        return false;
    }

    if input.has_template_types() {
        return true;
    }

    let concrete_types: Vec<_> =
        parameter_type.types.iter().filter(|atomic| !matches!(atomic, TAtomic::GenericParameter(_))).cloned().collect();

    !concrete_types.is_empty() && fits(context, input, &TUnion::from_vec(concrete_types))
}

fn adapt<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    expression: &Expression<'_>,
    expected: &TUnion,
) -> Option<TUnion>
where
    A: Arena,
{
    let expression = expression.unparenthesized();
    match expression {
        Expression::Instantiation(instantiation) => {
            adapt_instantiation(context, artifacts, expression, instantiation, expected)
        }
        Expression::Array(array) => adapt_array(context, artifacts, expression, array.elements.as_slice(), expected),
        Expression::LegacyArray(array) => {
            adapt_array(context, artifacts, expression, array.elements.as_slice(), expected)
        }
        Expression::Conditional(conditional) => match conditional.then {
            Some(then) => adapt_branches(context, artifacts, [then, conditional.r#else], expected),
            None => adapt_fallback(
                context,
                artifacts,
                artifacts.get_expression_type(conditional.condition)?.to_truthy(),
                conditional.r#else,
                expected,
            ),
        },
        Expression::Binary(binary) if binary.operator.is_null_coalesce() => adapt_fallback(
            context,
            artifacts,
            artifacts.get_expression_type(binary.lhs)?.to_non_nullable(),
            binary.rhs,
            expected,
        ),
        Expression::Match(r#match) => {
            adapt_branches(context, artifacts, r#match.arms.iter().map(|arm| arm.expression()), expected)
        }
        _ => None,
    }
}

fn adapt_fallback<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    value: TUnion,
    fallback: &Expression<'_>,
    expected: &TUnion,
) -> Option<TUnion>
where
    A: Arena,
{
    let fallback = adapt(context, artifacts, fallback, expected)?;

    Some(add_optional_union_type(fallback, Some(&value), context.codebase))
}

fn adapt_branches<'ast, 'arena, A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    branches: impl IntoIterator<Item = &'ast Expression<'arena>>,
    expected: &TUnion,
) -> Option<TUnion>
where
    'arena: 'ast,
    A: Arena,
{
    let mut adapts = false;
    let mut result = None;
    for branch in branches {
        let branch_type = match adapt(context, artifacts, branch, expected) {
            Some(adapted) => {
                adapts = true;
                adapted
            }
            None => artifacts.get_expression_type(branch)?.clone(),
        };

        result = Some(add_optional_union_type(branch_type, result.as_ref(), context.codebase));
    }

    result.filter(|_| adapts)
}

fn adapt_array<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    expression: &Expression<'_>,
    elements: &[ArrayElement<'_>],
    expected: &TUnion,
) -> Option<TUnion>
where
    A: Arena,
{
    let [TAtomic::Array(array)] = artifacts.get_expression_type(expression)?.types.as_ref() else {
        return None;
    };

    let expected_value =
        expected.types.iter().find_map(|atomic| get_iterable_value_parameter(atomic, context.codebase))?;

    let mut array = array.clone();
    let mut adapts = false;
    let mut next_index = 0i64;
    for element in elements {
        if element.is_variadic() {
            return None;
        }

        let value = element.get_value()?;
        let key = match element.get_key() {
            Some(key) => literal_array_key(key)?,
            None => ArrayKey::Integer(next_index),
        };

        if let ArrayKey::Integer(index) = key {
            next_index = next_index.max(index.saturating_add(1));
        }

        let expected_item = expected_item_type(context, expected, &key);
        let Some(adapted) = adapt(context, artifacts, value, expected_item.as_ref().unwrap_or(&expected_value)) else {
            continue;
        };

        let item = match &mut array {
            TArray::List(list) => {
                Arc::make_mut(list.known_elements.as_mut()?).get_mut(&usize::try_from(key.get_integer()?).ok()?)?
            }
            TArray::Keyed(keyed) => Arc::make_mut(keyed.known_items.as_mut()?).get_mut(&key)?,
        };

        item.1 = adapted;
        adapts = true;
    }

    adapts.then(|| wrap_atomic(TAtomic::Array(array)))
}

fn adapt_instantiation<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    expression: &Expression<'_>,
    instantiation: &Instantiation<'_>,
    expected: &TUnion,
) -> Option<TUnion>
where
    A: Arena,
{
    let [TAtomic::Object(TObject::Named(object))] = artifacts.get_expression_type(expression)?.types.as_ref() else {
        return None;
    };

    let metadata = context.codebase.get_class_like(object.name.as_bytes())?;

    expected.types.iter().find_map(|atomic| {
        let TAtomic::Object(TObject::Named(expected_object)) = atomic else {
            return None;
        };

        let type_parameters = expected_type_parameters(context, metadata, object, expected_object)?;
        constructor_accepts(context, artifacts, metadata, &type_parameters, instantiation).then(|| {
            let mut object = object.clone();
            object.type_parameters = Some(type_parameters);

            wrap_atomic(TAtomic::Object(TObject::Named(object)))
        })
    })
}

fn expected_type_parameters<A>(
    context: &Context<'_, '_, A>,
    metadata: &ClassLikeMetadata,
    object: &TNamedObject,
    expected: &TNamedObject,
) -> Option<Box<[TUnion]>>
where
    A: Arena,
{
    let expected_parameters = expected.type_parameters.as_deref()?;
    let expected_metadata = context.codebase.get_class_like(expected.name.as_bytes())?;
    let mut type_parameters = object.type_parameters.clone()?;
    if metadata.name == expected_metadata.name {
        return (type_parameters.len() == expected_parameters.len()).then(|| expected_parameters.into());
    }

    for (template_name, extended_type) in metadata.template_extended_parameters.get(&expected_metadata.name)? {
        if let [TAtomic::GenericParameter(parameter)] = extended_type.types.as_ref()
            && parameter.defining_entity == GenericParent::ClassLike(metadata.name)
            && let Some(expected_type) = expected_metadata
                .get_template_index_for_name(*template_name)
                .and_then(|index| expected_parameters.get(index))
            && let Some(type_parameter) = metadata
                .get_template_index_for_name(parameter.parameter_name)
                .and_then(|index| type_parameters.get_mut(index))
        {
            *type_parameter = expected_type.clone();
        }
    }

    Some(type_parameters)
}

fn constructor_accepts<A>(
    context: &Context<'_, '_, A>,
    artifacts: &AnalysisArtifacts,
    metadata: &ClassLikeMetadata,
    type_parameters: &[TUnion],
    instantiation: &Instantiation<'_>,
) -> bool
where
    A: Arena,
{
    let constructor_id = context
        .codebase
        .get_declaring_method_identifier(&MethodIdentifier::new(metadata.original_name, word("__construct")));
    let (Some(constructor), Some(declaring_class)) = (
        context.codebase.get_method_by_id(&constructor_id),
        context.codebase.get_class_like(constructor_id.get_class_name().as_bytes()),
    ) else {
        return true;
    };

    let mut templates = TemplateResult::default();
    for (template_name, template) in &declaring_class.template_types {
        if let Some(type_parameter) = get_specialized_template_type(
            context.codebase,
            *template_name,
            declaring_class.name,
            metadata,
            Some(type_parameters),
        ) {
            templates.add_lower_bound(*template_name, template.defining_entity, type_parameter);
        }
    }

    let arguments = instantiation.argument_list.iter().flat_map(|list| list.arguments.iter());
    arguments.enumerate().all(|(offset, argument)| {
        let parameter = match argument {
            Argument::Positional(_) => constructor
                .parameters
                .get(offset)
                .or_else(|| constructor.parameters.last().filter(|parameter| parameter.flags.is_variadic())),
            Argument::Named(named) => {
                let name = concat_word!(b"$", named.name.value);

                constructor.parameters.iter().find(|parameter| parameter.name.0 == name)
            }
        };

        let Some((parameter, declared)) =
            parameter.and_then(|parameter| Some((parameter, &parameter.type_metadata.as_ref()?.type_union)))
        else {
            return true;
        };

        let mut parameter_type = inferred_type_replacer::replace_with_polarity(
            declared,
            &templates,
            context.codebase,
            Variance::Contravariant,
        );

        if parameter_type == *declared {
            return true;
        }

        if parameter.flags.is_by_reference() {
            return false;
        }

        expander::expand_union(
            context.codebase,
            &mut parameter_type,
            &TypeExpansionOptions {
                self_class: Some(declaring_class.name),
                static_class_type: StaticClassType::Exact(metadata.name),
                ..Default::default()
            },
        );

        let value = argument.value();
        let Some(value_type) = artifacts.get_expression_type(value) else {
            return false;
        };

        if argument.is_unpacked() {
            return parameter.flags.is_variadic()
                && value_type.types.iter().all(|atomic| {
                    get_iterable_value_parameter(atomic, context.codebase)
                        .is_some_and(|item_type| fits_parameter(context, &item_type, &parameter_type))
                });
        }

        fits_parameter(context, value_type, &parameter_type)
            || infer_for_expected_type(context, artifacts, value, &parameter_type).is_some()
    })
}
