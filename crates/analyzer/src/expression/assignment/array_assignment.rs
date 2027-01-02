use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use mago_allocator::Arena;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::is_certain_item;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringCasing;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_empty_keyed_array;
use mago_codex::ttype::get_int;
use mago_codex::ttype::get_iterable_parameters;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_negative_int;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::widen_numeric_string_key;
use mago_codex::ttype::wrap_atomic;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::empty_word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::ReferenceConstraintSource;
use crate::error::AnalysisError;
use crate::expression::access::property_access::is_isset_from_loop_mixed;
use crate::expression::assignment::PropertyWriteKind;
use crate::expression::assignment::get_dynamic_variable_id;
use crate::expression::assignment::property_assignment;
use crate::expression::assignment::static_property_assignment;
use crate::expression::assignment::write_through_references;
use crate::expression::binary::arithmetic::report_fractional_float_operand;
use crate::utils::expected_type::infer_written_item_type;
use crate::utils::expression::array::ArrayTarget;
use crate::utils::expression::array::drop_ignored_parts;
use crate::utils::expression::array::get_array_target_type_given_index;
use crate::utils::expression::array::may_be_integer_string;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_index_id;
use crate::utils::expression::get_root_expression_id;

pub(crate) fn analyze<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    array_target: ArrayTarget<'_, 'arena>,
    assign_value_type: &TUnion,
    assigned_value: Option<&Expression<'arena>>,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let mut array_target_expressions = vec![array_target];
    while let Some(next_target) = array_target_expressions.last().and_then(|expr| match expr.get_array() {
        Expression::ArrayAccess(aa) => Some(ArrayTarget::Access(aa)),
        Expression::ArrayAppend(aa) => Some(ArrayTarget::Append(aa)),
        _ => None,
    }) {
        array_target_expressions.push(next_target);
    }

    let root_array_expression = unsafe {
        // SAFETY: We know that `array_target_expressions` is not empty because we started with at least one `ArrayTarget`.
        array_target_expressions.last().unwrap_unchecked().get_array()
    };

    if let Some(created_root_type) = get_created_root_type(context, block_context, root_array_expression) {
        artifacts.set_expression_type(root_array_expression, created_root_type);
    } else if artifacts.get_expression_type(root_array_expression).is_none() {
        let was_inside_general_use = block_context.flags.inside_general_use();
        block_context.flags.set_inside_general_use(true);
        root_array_expression.analyze(context, block_context, artifacts)?;
        block_context.flags.set_inside_general_use(was_inside_general_use);
    }

    let mut root_array_type =
        artifacts.get_rc_expression_type(root_array_expression).cloned().unwrap_or_else(|| Rc::new(get_mixed()));
    let root_is_array_access_object =
        root_array_type.types.iter().all(|atomic| atomic.extends_or_implements(context.codebase, b"ArrayAccess"));
    let root_is_array = root_array_type.types.iter().all(TAtomic::is_array);

    let written_type = assigned_value.and_then(|value| {
        infer_written_item_type(context, artifacts, value, &root_array_type, &array_target_expressions)
    });
    let assign_value_type = written_type.as_ref().unwrap_or(assign_value_type);
    let mut current_type = Rc::clone(&root_array_type);

    let root_var_id = get_block_expression_id(root_array_expression, context, block_context)
        .or_else(|| get_dynamic_variable_id(root_array_expression, artifacts));
    let writes_container_directly = array_target_expressions.len() == 1;
    let inner_string_offset = match array_target_expressions.as_slice() {
        [ArrayTarget::Access(inner), _] => Some(inner.index),
        _ => None,
    };
    let mut written_keys = Vec::new();
    let current_index = analyze_nested_array_assignment(
        context,
        block_context,
        artifacts,
        array_target_expressions,
        assign_value_type,
        root_var_id,
        &mut root_array_type,
        &mut current_type,
        &mut written_keys,
    )?;

    let root_is_string = root_array_type.types.iter().any(|atomic| match atomic {
        TAtomic::GenericParameter(parameter) => parameter.constraint.has_string(),
        atomic => atomic.is_string(),
    });

    let index_type = current_index
        .map(|current_index| get_written_key_type(artifacts, current_index).unwrap_or_else(|| Rc::new(get_arraykey())));

    if let (Some(current_index), Some(index_type)) = (current_index, &index_type)
        && (root_array_type.has_array() || root_is_string)
    {
        report_fractional_float_operand(context, current_index.span(), index_type, "This array key");
    }

    let key_values = index_type.as_deref().map(get_index_literal_types).unwrap_or_default();
    let definite = writes_every_key(block_context, &key_values, current_index);

    let mut root_array_type = Rc::unwrap_or_clone(root_array_type);
    drop_offset_write_failures(context, &mut root_array_type, root_is_string);

    let root_array_type = if !key_values.is_empty() {
        write_under_keys(
            context,
            root_array_type,
            &current_type,
            &(key_values, index_type.clone(), definite),
            &written_keys,
            assign_value_type,
        )
    } else if !root_is_string {
        update_array_assignment_child_type(
            context,
            block_context,
            index_type.as_ref(),
            &current_type,
            root_array_type,
            array_target.span(),
            root_var_id.is_none_or(|id| !block_context.references_in_scope.contains_key(&id)),
            (!writes_container_directly).then(|| {
                inner_string_offset.is_some_and(|index| {
                    artifacts.get_expression_type(index).is_none_or(|index_type| {
                        index_type.has_int() || index_type.has_array_key() || index_type.has_mixed()
                    })
                })
            }),
        )
    } else {
        root_array_type
    };

    let root_array_type = if root_is_string && writes_container_directly {
        write_string_offset(root_array_type, index_type.as_deref(), assign_value_type)
    } else {
        root_array_type
    };

    let was_target_analyzed = block_context.flags.target_operands_analyzed();
    block_context.flags.set_target_operands_analyzed(true);
    if let Expression::Access(Access::Property(property_access)) = &root_array_expression {
        property_assignment::analyze(
            context,
            block_context,
            artifacts,
            property_access,
            &root_array_type,
            Some(root_array_expression),
            if root_is_array_access_object {
                PropertyWriteKind::ArrayAccessMutation
            } else {
                PropertyWriteKind::Mutation
            },
        )?;

        if !root_is_array_access_object {
            property_assignment::record_initialization(block_context, property_access);
        }
    } else if let Expression::Access(Access::StaticProperty(property_access)) = &root_array_expression
        && root_is_array
    {
        let (result, issues) = context.record(|context| {
            static_property_assignment::analyze(
                context,
                block_context,
                artifacts,
                property_access,
                &root_array_type,
                None,
                root_var_id,
                PropertyWriteKind::Mutation,
            )
        });

        result?;
        context.collector.extend(issues.into_iter().filter(|issue| {
            issue.code.as_deref().is_some_and(|code| {
                code == IssueCode::InvalidPropertyAssignmentValue.as_str()
                    || code == IssueCode::PropertyTypeCoercion.as_str()
                    || code == IssueCode::MixedPropertyTypeCoercion.as_str()
            })
        }));
    }
    block_context.flags.set_target_operands_analyzed(was_target_analyzed);

    let root_array_type = if root_is_array_access_object
        && writes_container_directly
        && matches!(root_array_expression, Expression::Variable(_))
    {
        pin_open_type_parameters(context, root_array_type, index_type.as_deref(), assign_value_type)
    } else {
        root_array_type
    };

    let root_array_type = Rc::new(root_array_type);
    if let Some(root_var_id) = &root_var_id {
        block_context.locals.insert(*root_var_id, Rc::clone(&root_array_type));
        block_context.forget_in_array_facts(*root_var_id);
        block_context.assigned_variable_ids.insert(*root_var_id, array_target.span().start_offset());
        write_through_references(
            context,
            block_context,
            artifacts,
            *root_var_id,
            array_target.span().start_offset(),
            true,
        );

        if let Some(constraint) = block_context.by_reference_constraints.get(root_var_id)
            && let Some(constraint_type) = constraint.constraint_type.as_ref()
            && !union_comparator::is_contained_by(
                context.codebase,
                &root_array_type,
                constraint_type,
                root_array_type.ignore_nullable_issues(),
                root_array_type.ignore_falsable_issues(),
                false,
                &mut ComparisonResult::default(),
            )
        {
            let new_type_str = root_array_type.get_id();
            let constraint_type_str = constraint_type.get_id();

            let issue = match constraint.source {
                ReferenceConstraintSource::Parameter => Issue::error(format!(
                    "Invalid modification of by-reference parameter `{root_var_id}`.",
                ))
                .with_annotation(
                    Annotation::primary(root_array_expression.span()).with_message(format!(
                        "This results in type `{new_type_str}`, but the parameter expects `{constraint_type_str}`.",
                    )),
                )
                .with_annotation(
                    Annotation::secondary(constraint.constraint_span)
                        .with_message("Parameter is defined with a by-reference type constraint here."),
                )
                .with_note(
                    "Modifying a by-reference parameter to an incompatible type can cause unexpected `TypeError`s in the calling scope.",
                )
                .with_help(
                    "If the parameter should have a different type on exit, declare it using a `@param-out` docblock tag.",
                ),
                _ => Issue::error(format!(
                    "Potentially invalid modification of referenced variable `{root_var_id}`.",
                ))
                .with_annotation(
                    Annotation::primary(root_array_expression.span()).with_message(format!(
                        "This results in type `{new_type_str}`, which may violate a reference constraint.",
                    )),
                )
                .with_annotation(
                    Annotation::secondary(constraint.constraint_span).with_message(format!(
                        "Variable was passed as a by-reference argument here, constraining it to type `{constraint_type_str}`.",
                    )),
                ),
            };

            context.collector.report_with_code(IssueCode::ReferenceConstraintViolation, issue);
        }
    }

    artifacts.set_rc_expression_type(&root_array_expression, root_array_type);

    Ok(())
}

/// Binds the open (`_`) type arguments of an `ArrayAccess` object to the key and value written through `offsetSet()`.
fn pin_open_type_parameters<A>(
    context: &Context<'_, '_, A>,
    mut container_type: TUnion,
    key_type: Option<&TUnion>,
    value_type: &TUnion,
) -> TUnion
where
    A: Arena,
{
    for atomic in container_type.types.to_mut() {
        let TAtomic::Object(TObject::Named(named_object)) = atomic else {
            continue;
        };

        let Some(type_parameters) = named_object.type_parameters.as_mut() else {
            continue;
        };

        if !type_parameters.iter().any(TUnion::is_placeholder) {
            continue;
        }

        let Some(class_metadata) = context.codebase.get_class_like(named_object.name.as_bytes()) else {
            continue;
        };

        let Some(offset_set) = context.codebase.get_declaring_method(named_object.name.as_bytes(), b"offsetSet") else {
            continue;
        };

        for (parameter, written_type) in offset_set.parameters.iter().zip([key_type, Some(value_type)]) {
            let (Some(written_type), Some(parameter_type)) = (written_type, parameter.get_type_metadata()) else {
                continue;
            };

            let [TAtomic::GenericParameter(template)] = parameter_type.type_union.types.as_ref() else {
                continue;
            };

            if template.defining_entity != GenericParent::ClassLike(class_metadata.name) {
                continue;
            }

            if let Some(slot) = class_metadata
                .template_types
                .get_index_of(&template.parameter_name)
                .and_then(|index| type_parameters.get_mut(index))
                && slot.is_placeholder()
            {
                let mut pinned = written_type.clone();
                pinned.widen_scalars();
                *slot = pinned;
            }
        }
    }

    container_type
}

type WrittenKeys = (Vec<TAtomic>, Option<Rc<TUnion>>, bool);

fn write_under_keys<A>(
    context: &Context<'_, '_, A>,
    container: TUnion,
    current_type: &TUnion,
    (key_values, key_type, definite): &WrittenKeys,
    below: &[WrittenKeys],
    value: &TUnion,
) -> TUnion
where
    A: Arena,
{
    const MAX_ENTRIES_WRITTEN_APART: usize = 256;

    let entries = below.iter().fold(key_values.len(), |entries, (keys, ..)| entries.saturating_mul(keys.len().max(1)));
    let created;
    let (current_type, below) = if below.is_empty() || key_values.len() < 2 || entries > MAX_ENTRIES_WRITTEN_APART {
        (current_type, [].as_slice())
    } else {
        created = write_below(context, None, below, value);
        (&created, below)
    };

    update_type_with_key_values(
        context,
        container,
        current_type,
        key_values,
        key_type.as_ref(),
        *definite,
        below,
        value,
    )
}

fn write_below<A>(context: &Context<'_, '_, A>, entry: Option<&TUnion>, below: &[WrittenKeys], value: &TUnion) -> TUnion
where
    A: Arena,
{
    let Some(((key_values, key_type, definite), deeper)) = below.split_last() else {
        return value.clone();
    };

    let mut container = entry.cloned().unwrap_or_else(get_empty_keyed_array);
    container.set_possibly_undefined(false, None);
    let writes_character = deeper.is_empty() && container.has_string();
    drop_offset_write_failures(context, &mut container, writes_character);

    let created = write_below(context, None, deeper, value);
    let written = update_type_with_key_values(
        context,
        container,
        &created,
        key_values,
        key_type.as_ref(),
        *definite,
        deeper,
        value,
    );

    if writes_character { write_string_offset(written, key_type.as_deref(), value) } else { written }
}

fn update_type_with_key_values<A>(
    context: &Context<'_, '_, A>,
    mut new_type: TUnion,
    current_type: &TUnion,
    key_values: &Vec<TAtomic>,
    key_type: Option<&Rc<TUnion>>,
    definite: bool,
    below: &[WrittenKeys],
    value: &TUnion,
) -> TUnion
where
    A: Arena,
{
    let mut has_matching_item = false;
    let key_type = key_type.map(normalize_key_type);
    let key_type = key_type.as_ref();

    if let Some(keyed_array) = get_key_template_array(&new_type) {
        let written_key = match key_type {
            Some(key_type) if key_values.is_empty() => Cow::Borrowed(key_type.as_ref()),
            _ => Cow::Owned(TUnion::from_vec(key_values.clone())),
        };

        match write_into_key_template(keyed_array, &written_key, current_type, context.codebase) {
            Ok(array) => return array,
            Err(array) => new_type = array,
        }
    }

    new_type.types = new_type
        .types
        .into_owned()
        .into_iter()
        .flat_map(|atomic_type| match atomic_type {
            TAtomic::GenericParameter(TGenericParameter { constraint, .. }) if constraint.types.len() > 1 => {
                constraint.types.to_vec()
            }
            atomic_type => vec![atomic_type],
        })
        .map(|atomic_type| {
            update_atomic_given_key(
                context,
                atomic_type,
                key_values,
                key_type,
                &mut has_matching_item,
                current_type,
                definite,
                below,
                value,
            )
        })
        .collect();

    if new_type.types.len() > 1 {
        new_type.types =
            combiner::combine(new_type.types.into_owned(), context.codebase, context.settings.combiner_options())
                .into();
    }

    new_type
}

fn get_key_template_array(array: &TUnion) -> Option<&TKeyedArray> {
    match array.types.as_ref() {
        [TAtomic::Array(TArray::Keyed(keyed_array))] if keyed_array.get_key_template().is_some() => Some(keyed_array),
        _ => None,
    }
}

fn write_into_key_template(
    keyed_array: &TKeyedArray,
    key: &TUnion,
    value: &TUnion,
    codebase: &CodebaseMetadata,
) -> Result<TUnion, TUnion> {
    if !key.types.is_empty() && keyed_array.accepts_entry(key, value, codebase) {
        let mut written_array = TKeyedArray { non_empty: true, ..keyed_array.clone() };
        if let Some(key) = key.get_single_array_key() {
            Arc::make_mut(written_array.known_items.get_or_insert_default()).insert(key, (false, value.clone()));
        } else {
            written_array.known_items = None;
        }

        Ok(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(written_array))))
    } else {
        Err(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed_array.specialize(None, codebase).into_owned()))))
    }
}

fn get_written_key_type(artifacts: &AnalysisArtifacts, index: &Expression<'_>) -> Option<Rc<TUnion>> {
    let mut key_type = Rc::clone(artifacts.get_rc_expression_type(index)?);
    if key_type.ignore_nullable_issues() || key_type.ignore_falsable_issues() {
        drop_ignored_parts(Rc::make_mut(&mut key_type));
    }

    Some(key_type)
}

fn normalize_key_type(key_type: &Rc<TUnion>) -> Rc<TUnion> {
    if key_type.is_mixed() {
        return Rc::new(get_arraykey());
    }

    let is_template_stored_otherwise = |atomic: &TAtomic| {
        matches!(
            atomic,
            TAtomic::GenericParameter(parameter)
                if !parameter.constraint.is_mixed()
                    && (!parameter.constraint.is_always_array_key(false)
                        || widen_numeric_string_key(&parameter.constraint).is_some())
        )
    };

    if !key_type.types.iter().any(|atomic| {
        is_template_stored_otherwise(atomic)
            || matches!(
                atomic,
                TAtomic::Null
                    | TAtomic::Object(_)
                    | TAtomic::Array(_)
                    | TAtomic::Iterable(_)
                    | TAtomic::Resource(_)
                    | TAtomic::Scalar(TScalar::Bool(_) | TScalar::Float(_) | TScalar::Generic | TScalar::Numeric)
            )
    }) {
        return widen_numeric_string_key(key_type).map_or_else(|| Rc::clone(key_type), Rc::new);
    }

    let mut types = Vec::with_capacity(key_type.types.len());
    for atomic in key_type.types.iter() {
        match atomic {
            TAtomic::Null => types.push(TAtomic::Scalar(TScalar::String(TString::known_literal(empty_word())))),
            TAtomic::Scalar(TScalar::Bool(boolean)) => {
                types.push(TAtomic::Scalar(
                    boolean.value.map_or(TScalar::Integer(TInteger::Range(0, 1)), |value| {
                        TScalar::literal_int(i64::from(value))
                    }),
                ));
            }
            TAtomic::Resource(_) => types.push(TAtomic::Scalar(TScalar::Integer(TInteger::From(1)))),
            TAtomic::Scalar(TScalar::Float(float)) => types.push(TAtomic::Scalar(TScalar::Integer(float.to_int()))),
            TAtomic::Scalar(TScalar::Generic | TScalar::Numeric) => types.push(TAtomic::Scalar(TScalar::ArrayKey)),
            TAtomic::Object(_) | TAtomic::Array(_) | TAtomic::Iterable(_) => {}
            TAtomic::GenericParameter(parameter) if is_template_stored_otherwise(atomic) => {
                let bound = Rc::new(TUnion::clone(&parameter.constraint));
                types.extend(normalize_key_type(&bound).types.iter().cloned());
            }
            _ => types.push(atomic.clone()),
        }
    }

    if types.is_empty() {
        return Rc::new(get_arraykey());
    }

    let normalized = TUnion::from_vec(types);
    Rc::new(widen_numeric_string_key(&normalized).unwrap_or(normalized))
}

fn update_atomic_given_key<A>(
    context: &Context<'_, '_, A>,
    mut atomic_type: TAtomic,
    key_values: &Vec<TAtomic>,
    key_type: Option<&Rc<TUnion>>,
    has_matching_item: &mut bool,
    current_type: &TUnion,
    definite: bool,
    below: &[WrittenKeys],
    value: &TUnion,
) -> TAtomic
where
    A: Arena,
{
    if let TAtomic::GenericParameter(TGenericParameter { constraint, .. }) = &atomic_type
        && constraint.types.len() == 1
    {
        return update_atomic_given_key(
            context,
            constraint.types[0].clone(),
            key_values,
            key_type,
            has_matching_item,
            current_type,
            definite,
            below,
            value,
        );
    }

    let written = |entry: &TUnion, may_be_missing: bool| {
        if below.is_empty() {
            return Cow::Borrowed(current_type);
        }

        let written = write_below(context, Some(entry), below, value);
        Cow::Owned(if may_be_missing {
            combine_union_types(&written, current_type, context.codebase, context.settings.combiner_options())
        } else {
            written
        })
    };

    if atomic_type.is_null() || atomic_type.is_void() {
        atomic_type = TAtomic::Array(TArray::List(TList {
            element_type: Arc::new(get_never()),
            known_elements: None,
            known_count: None,
            non_empty: false,
        }));
    }

    if key_values.is_empty() {
        let Some((array_key_type, array_value_type)) = get_iterable_parameters(&atomic_type, context.codebase) else {
            return atomic_type;
        };

        let TAtomic::Array(array) = &mut atomic_type else {
            return atomic_type;
        };

        let block_widening = if let TArray::Keyed(keyed_array) = &*array
            && keyed_array.has_exclusively_string_keys()
            && let Some(k) = key_type
        {
            k.has_int() && !(k.has_string() || k.has_nullish())
        } else {
            false
        };

        if block_widening {
            // Don't widen key or value. The array keeps its declared type.
            // The mismatch is reported by the array access analysis.
            return atomic_type;
        }

        let current_type = if key_type.is_none() || array_value_type.is_never() {
            Cow::Borrowed(current_type)
        } else {
            written(&array_value_type, true)
        };
        let combined_value_type =
            add_union_type(array_value_type, &current_type, context.codebase, context.settings.combiner_options());

        if array.is_empty() && key_type.is_none() {
            *array = TArray::List(TList {
                element_type: Arc::new(combined_value_type),
                known_elements: None,
                known_count: None,
                non_empty: true,
            });
        } else {
            match array {
                TArray::List(_) if let Some(key_type) = key_type.filter(|key_type| breaks_list(key_type)) => {
                    *array = TArray::Keyed(TKeyedArray {
                        parameters: Some((
                            Arc::new(add_union_type(
                                array_key_type,
                                key_type,
                                context.codebase,
                                context.settings.combiner_options(),
                            )),
                            Arc::new(combined_value_type),
                        )),
                        known_items: None,
                        non_empty: true,
                        known_non_list: true,
                    });
                }
                TArray::List(list) => {
                    list.element_type = Arc::new(combined_value_type);

                    list.known_elements = None;
                    list.known_count = None;
                    list.non_empty = true;
                }
                TArray::Keyed(keyed_array) => {
                    if key_type.is_none()
                        && keyed_array.parameters.is_none()
                        && let Some(known_items) = keyed_array.known_items.as_mut().map(Arc::make_mut)
                    {
                        let max_int_key =
                            known_items.keys().filter_map(ArrayKey::get_integer).filter(|&k| k >= 0).max();
                        let next_key = max_int_key.map_or(0, |m| m + 1);

                        known_items.insert(ArrayKey::Integer(next_key), (false, current_type.into_owned()));
                        keyed_array.non_empty = true;
                    } else {
                        keyed_array.parameters = Some((
                            Arc::new(add_union_type(
                                array_key_type,
                                &key_type.map_or_else(get_int, |rc| (**rc).clone()),
                                context.codebase,
                                context.settings.combiner_options(),
                            )),
                            Arc::new(combined_value_type),
                        ));

                        keyed_array.known_items = None;
                        keyed_array.non_empty = true;
                    }
                }
            }
        }
    } else {
        let possible_type = || {
            let mut possible_type = current_type.clone();
            possible_type.set_possibly_undefined(true, None);
            possible_type
        };
        let widen = |entry: &TUnion, may_be_missing: bool| {
            let mut widened = combine_union_types(
                entry,
                &written(entry, may_be_missing),
                context.codebase,
                context.settings.combiner_options(),
            );
            widened.set_possibly_undefined(entry.possibly_undefined(), None);
            widened
        };

        for key_value in key_values {
            if let TAtomic::Array(array) = &mut atomic_type {
                let array_key = if let Some(str) = key_value.get_literal_string_value() {
                    ArrayKey::from_string(word(str))
                } else if let Some(int) = key_value.get_literal_int_value() {
                    ArrayKey::Integer(int)
                } else {
                    continue;
                };

                match array {
                    TArray::List(list) => match array_key {
                        ArrayKey::Integer(key_value)
                            if key_value >= 0
                                && (!list.element_type.is_never()
                                    || key_value as usize
                                        <= list
                                            .known_elements
                                            .as_deref()
                                            .and_then(|elements| elements.keys().next_back())
                                            .map_or(0, |last| last + 1)) =>
                        {
                            *has_matching_item = true;

                            if let Some(known_elements) = list.known_elements.as_mut().map(Arc::make_mut) {
                                if let Some((pu, entry)) = known_elements.get_mut(&(key_value as usize)) {
                                    if definite {
                                        *entry = written(entry, *pu).into_owned();
                                        *pu = false;
                                    } else {
                                        *entry = widen(entry, *pu);
                                    }
                                } else if definite {
                                    known_elements.insert(key_value as usize, (false, current_type.clone()));
                                } else {
                                    known_elements.insert(key_value as usize, (true, possible_type()));
                                }
                            } else if definite {
                                list.known_elements =
                                    Some(BTreeMap::from([(key_value as usize, (false, current_type.clone()))]).into());
                            } else {
                                list.known_elements =
                                    Some(BTreeMap::from([(key_value as usize, (true, possible_type()))]).into());
                            }

                            list.non_empty = true;
                        }
                        ArrayKey::String(_) | ArrayKey::Integer(_) => {
                            *has_matching_item = true;

                            let parameters = if list.element_type.is_never() {
                                None
                            } else {
                                Some((Arc::new(get_non_negative_int()), Arc::clone(&list.element_type)))
                            };

                            let mut known_items = BTreeMap::new();
                            if let Some(known_elements) = list.known_elements.as_deref() {
                                for (k, v) in known_elements {
                                    known_items.insert(ArrayKey::Integer(*k as i64), v.clone());
                                }
                            }

                            if definite {
                                known_items.insert(array_key, (false, current_type.clone()));
                            } else {
                                known_items.insert(array_key, (true, possible_type()));
                            }

                            *array = TArray::Keyed(TKeyedArray {
                                parameters,
                                known_items: Some(known_items.into()),
                                non_empty: true,
                                known_non_list: true,
                            });
                        }
                        ArrayKey::ClassLikeConstant { .. } => {
                            // Unresolved class-like constant key; skip
                        }
                    },
                    TArray::Keyed(keyed_array) => {
                        *has_matching_item = true;

                        let rest_value = keyed_array
                            .parameters
                            .as_ref()
                            .filter(|(rest_key, _)| {
                                union_comparator::is_contained(context.codebase, &array_key.to_union(), rest_key)
                            })
                            .map(|(_, rest_value)| Arc::clone(rest_value));

                        if let Some(known_items) = keyed_array.known_items.as_mut().map(Arc::make_mut) {
                            if let Some((pu, entry)) = known_items.get_mut(&array_key) {
                                if definite {
                                    *entry = written(entry, *pu).into_owned();
                                    *pu = false;
                                } else {
                                    *entry = widen(entry, *pu);
                                }
                            } else if definite {
                                known_items.insert(array_key, (false, current_type.clone()));
                            } else if let Some(rest_value) = rest_value {
                                let mut entry = widen(&rest_value, true);
                                entry.set_possibly_undefined(true, None);
                                known_items.insert(array_key, (true, entry));
                            } else {
                                known_items.insert(array_key, (true, possible_type()));
                            }
                        } else if definite {
                            keyed_array.known_items =
                                Some(BTreeMap::from([(array_key, (false, current_type.clone()))]).into());
                        } else {
                            let entry = rest_value.map_or_else(possible_type, |rest_value| {
                                let mut entry = widen(&rest_value, true);
                                entry.set_possibly_undefined(true, None);
                                entry
                            });
                            keyed_array.known_items = Some(BTreeMap::from([(array_key, (true, entry))]).into());
                        }

                        keyed_array.non_empty = true;
                    }
                }
            }
        }
    }

    atomic_type
}

/// Drops what a write to an offset throws on, and turns `false` into the `null` PHP turns into an array, unless
/// nothing would be left.
fn drop_offset_write_failures<A>(context: &Context<'_, '_, A>, value: &mut TUnion, keeps_bools: bool)
where
    A: Arena,
{
    drop_ignored_parts(value);

    let rejects = |atomic: &TAtomic| match atomic {
        TAtomic::Scalar(TScalar::Integer(_) | TScalar::Float(_)) => true,
        TAtomic::Scalar(TScalar::Bool(_)) => !keeps_bools,
        TAtomic::Object(_) => !atomic.extends_or_implements(context.codebase, b"ArrayAccess"),
        TAtomic::GenericParameter(parameter) => {
            parameter.is_constrained_as_objecty() && !atomic.extends_or_implements(context.codebase, b"ArrayAccess")
        }
        _ => false,
    };

    if !value.types.iter().any(rejects) {
        return;
    }

    let types: Vec<TAtomic> = value
        .types
        .iter()
        .filter_map(|atomic| match atomic {
            TAtomic::Scalar(TScalar::Bool(boolean)) if !keeps_bools => (!boolean.is_true()).then_some(TAtomic::Null),
            atomic if rejects(atomic) => None,
            atomic => Some(atomic.clone()),
        })
        .collect();

    if !types.is_empty() {
        *value.types.to_mut() = types;
    }
}

fn can_hold_nested_write(value: &TUnion, strings: bool) -> bool {
    value.types.iter().any(|atomic| holds_nested_write(atomic, strings))
}

/// Whether a write through this value into one of its keys can succeed; on a number, `true` or resource it throws,
/// leaving the value as it was, and on a string it does unless `strings` says the write is to an int offset.
fn holds_nested_write(atomic: &TAtomic, strings: bool) -> bool {
    match atomic {
        TAtomic::Scalar(TScalar::String(_)) => strings,
        TAtomic::Scalar(TScalar::Integer(_) | TScalar::Float(_)) | TAtomic::Resource(_) => false,
        TAtomic::Scalar(TScalar::Bool(boolean)) => !boolean.is_true(),
        _ => true,
    }
}

fn breaks_list(key_type: &TUnion) -> bool {
    key_type.types.iter().all(|key| match key {
        TAtomic::Scalar(TScalar::String(_) | TScalar::ClassLikeString(_)) => true,
        TAtomic::Scalar(TScalar::Integer(integer)) => integer.get_bounds().1.is_some_and(|max| max < 0),
        _ => false,
    })
}

fn update_array_assignment_child_type<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    key_type: Option<&Rc<TUnion>>,
    value_type: &TUnion,
    mut root_type: TUnion,
    target_span: mago_span::Span,
    mark_non_empty: bool,
    nested_write_into_strings: Option<bool>,
) -> TUnion
where
    A: Arena,
{
    let written_value_type;
    let value_type = match nested_write_into_strings {
        Some(strings) if value_type.types.iter().any(|atomic| !holds_nested_write(atomic, strings)) => {
            let holders: Vec<TAtomic> =
                value_type.types.iter().filter(|atomic| holds_nested_write(atomic, strings)).cloned().collect();
            if holders.is_empty() {
                value_type
            } else {
                written_value_type = TUnion::from_vec(holders);
                &written_value_type
            }
        }
        _ => value_type,
    };

    let mut collection_types = Vec::new();
    let mut extended_shape = false;
    let mut extended_lists: Vec<TAtomic> = Vec::new();

    if let Some(key_type) = key_type {
        let key_type = normalize_key_type(key_type);
        if let Some(keyed_array) = get_key_template_array(&root_type) {
            match write_into_key_template(keyed_array, &key_type, value_type, context.codebase) {
                Ok(array) => return array,
                Err(array) => root_type = array,
            }
        }

        let breaks_list = breaks_list(&key_type);
        let may_be_int_key = key_type.types.iter().any(may_be_integer_string);

        for original_type in root_type.types.as_ref() {
            match original_type {
                TAtomic::Array(array_type) => match array_type {
                    TArray::List(list) if breaks_list => {
                        let known_items = list.known_elements.as_deref().map(|known_elements| {
                            known_elements
                                .iter()
                                .map(|(index, (optional, entry))| {
                                    let entry = if may_be_int_key {
                                        combine_union_types(
                                            entry,
                                            value_type,
                                            context.codebase,
                                            CombinerOptions::default(),
                                        )
                                    } else {
                                        entry.clone()
                                    };

                                    (ArrayKey::Integer(*index as i64), (*optional, entry))
                                })
                                .collect::<BTreeMap<_, _>>()
                                .into()
                        });

                        let value_type = if list.element_type.is_never() {
                            value_type.clone()
                        } else {
                            add_union_type(
                                value_type.clone(),
                                &list.element_type,
                                context.codebase,
                                CombinerOptions::default(),
                            )
                        };

                        collection_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                            parameters: Some((
                                Arc::new(add_union_type(
                                    get_non_negative_int(),
                                    &key_type,
                                    context.codebase,
                                    CombinerOptions::default(),
                                )),
                                Arc::new(value_type),
                            )),
                            known_items,
                            non_empty: true,
                            known_non_list: true,
                        })));
                        extended_lists.push(original_type.clone());
                    }
                    TArray::List(list) => {
                        let known_elements = list.known_elements.as_deref().map(|elements| {
                            let mut elements = elements.clone();
                            for (index, (_, entry)) in &mut elements {
                                if nested_write_into_strings
                                    .is_some_and(|strings| !can_hold_nested_write(entry, strings))
                                {
                                    continue;
                                }

                                let index_type =
                                    TUnion::from_atomic(TAtomic::Scalar(TScalar::literal_int(*index as i64)));
                                if union_comparator::can_be_identical(context.codebase, &index_type, &key_type) {
                                    *entry = combine_union_types(
                                        entry,
                                        value_type,
                                        context.codebase,
                                        CombinerOptions::default(),
                                    );
                                }
                            }

                            Arc::new(elements)
                        });

                        collection_types.push(TAtomic::Array(TArray::List(TList {
                            element_type: Arc::new(value_type.clone()),
                            known_elements,
                            known_count: None,
                            non_empty: true,
                        })));
                    }
                    TArray::Keyed(keyed_array) => {
                        if keyed_array.get_known_items().is_none()
                            && keyed_array.get_generic_parameters().is_none()
                            && root_type.types.len() > 1
                            && root_type.types.iter().any(|t| matches!(t, TAtomic::Array(TArray::List(_))))
                        {
                            continue;
                        }

                        let widened_known_items = keyed_array.get_known_items().map(|items| {
                            let mut items = items.clone();
                            for (item_key, (_, entry)) in items.iter_mut() {
                                if nested_write_into_strings
                                    .is_some_and(|strings| !can_hold_nested_write(entry, strings))
                                {
                                    continue;
                                }

                                let item_key_type = TUnion::from_atomic(item_key.to_atomic());
                                if may_be_int_key && item_key.is_integer()
                                    || union_comparator::can_be_identical(context.codebase, &item_key_type, &key_type)
                                {
                                    *entry = combine_union_types(
                                        entry,
                                        value_type,
                                        context.codebase,
                                        CombinerOptions::default(),
                                    );
                                }
                            }
                            items
                        });

                        collection_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                            parameters: Some((Arc::new((*key_type).clone()), Arc::new(value_type.clone()))),
                            known_items: widened_known_items.map(Into::into),
                            non_empty: true,
                            known_non_list: keyed_array.known_non_list,
                        })));
                    }
                },
                TAtomic::Null | TAtomic::Void => {
                    collection_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                        parameters: Some((Arc::new((*key_type).clone()), Arc::new(value_type.clone()))),
                        known_items: None,
                        non_empty: true,
                        known_non_list: false,
                    })));
                }
                _ => (),
            }
        }
    } else {
        if let Some(keyed_array) = get_key_template_array(&root_type) {
            root_type = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(
                keyed_array.specialize(None, context.codebase).into_owned(),
            )));
        }

        for original_type in root_type.types.as_ref() {
            match original_type {
                TAtomic::Array(array) => match array {
                    TArray::List(list) => {
                        // Track individual array elements outside loops when element_type is never,
                        // but only up to the threshold to prevent memory explosion on files with
                        // thousands of array pushes.
                        let current_known_count = list.known_elements.as_deref().map_or(0, BTreeMap::len);
                        let all_known_elements_set = list
                            .known_elements
                            .as_deref()
                            .is_none_or(|elements| elements.values().all(is_certain_item));

                        if !block_context.flags.inside_loop()
                            && list.element_type.is_never()
                            && all_known_elements_set
                            && current_known_count < context.settings.array_combination_threshold as usize
                        {
                            let mut known_elements = list.known_elements.as_deref().cloned().unwrap_or_default();
                            known_elements.insert(current_known_count, (false, value_type.clone()));

                            collection_types.push(TAtomic::Array(TArray::List(TList {
                                element_type: Arc::new(get_never()),
                                known_elements: Some(known_elements.into()),
                                known_count: None,
                                non_empty: true,
                            })));
                            extended_lists.push(original_type.clone());
                        } else if !all_known_elements_set {
                            let element_type = list
                                .known_elements
                                .iter()
                                .flat_map(|elements| elements.values().map(|(_, element)| element))
                                .chain((!list.element_type.is_never()).then_some(list.element_type.as_ref()))
                                .fold(value_type.clone(), |combined, element| {
                                    add_union_type(combined, element, context.codebase, CombinerOptions::default())
                                });

                            collection_types.push(TAtomic::Array(TArray::List(TList {
                                element_type: Arc::new(element_type),
                                known_elements: None,
                                known_count: None,
                                non_empty: true,
                            })));
                            extended_lists.push(original_type.clone());
                        } else {
                            collection_types.push(TAtomic::Array(TArray::List(TList {
                                element_type: Arc::new(value_type.clone()),
                                known_elements: None,
                                known_count: None,
                                non_empty: true,
                            })));
                        }
                    }
                    TArray::Keyed(existing_array) => {
                        if !block_context.flags.inside_loop()
                            && existing_array.parameters.is_none()
                            && let Some(known_items) = existing_array.known_items.as_deref()
                        {
                            let max_int_key =
                                known_items.keys().filter_map(ArrayKey::get_integer).filter(|&k| k >= 0).max();

                            if max_int_key == Some(i64::MAX) {
                                let max_entry_optional = known_items
                                    .get(&ArrayKey::Integer(i64::MAX))
                                    .is_some_and(|(optional, _)| *optional);

                                report_array_append_overflow(context, target_span, max_entry_optional);

                                collection_types.push(TAtomic::Array(TArray::Keyed(existing_array.clone())));
                                extended_shape = true;
                                continue;
                            }

                            let next_key = max_int_key.map_or(0, |m| m + 1);

                            let mut new_items = known_items.clone();
                            new_items.insert(ArrayKey::Integer(next_key), (false, value_type.clone()));

                            collection_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                                known_items: Some(new_items.into()),
                                parameters: None,
                                non_empty: true,
                                known_non_list: existing_array.known_non_list,
                            })));

                            extended_shape = true;
                        } else if let Some((key_type, existing_value_type)) = &existing_array.parameters {
                            let mut keys = vec![TAtomic::Scalar(TScalar::literal_int(0))];
                            if let Some(max_known_key) = existing_array
                                .known_items
                                .as_deref()
                                .and_then(|items| items.keys().filter_map(ArrayKey::get_integer).max())
                                .filter(|key| *key < i64::MAX)
                            {
                                keys.push(TAtomic::Scalar(TScalar::literal_int(max_known_key + 1)));
                            }

                            keys.extend(key_type.types.iter().map(|key| match key {
                                TAtomic::Scalar(TScalar::Integer(integer)) => {
                                    let (from, to) = integer.get_bounds();
                                    TAtomic::Scalar(TScalar::Integer(TInteger::from_bounds(
                                        from,
                                        to.map(|to| to.saturating_add(1)),
                                    )))
                                }
                                key => key.clone(),
                            }));

                            collection_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                                known_items: existing_array.known_items.clone(),
                                parameters: Some((
                                    Arc::new(TUnion::from_vec(combiner::combine(
                                        keys,
                                        context.codebase,
                                        context.settings.combiner_options(),
                                    ))),
                                    Arc::new(combine_union_types(
                                        existing_value_type,
                                        value_type,
                                        context.codebase,
                                        context.settings.combiner_options(),
                                    )),
                                )),
                                non_empty: true,
                                known_non_list: existing_array.known_non_list,
                            })));

                            extended_shape = true;
                        } else {
                            collection_types.push(TAtomic::Array(TArray::List(TList {
                                element_type: Arc::new(value_type.clone()),
                                known_elements: None,
                                known_count: None,
                                non_empty: true,
                            })));
                        }
                    }
                },
                TAtomic::Null | TAtomic::Void => {
                    collection_types.push(TAtomic::Array(TArray::List(TList {
                        element_type: Arc::new(value_type.clone()),
                        known_elements: None,
                        known_count: None,
                        non_empty: true,
                    })));
                }
                _ => (),
            }
        }
    }

    root_type.types.to_mut().retain(|t| !t.is_null() && !t.is_void() && !extended_lists.contains(t));
    if extended_shape {
        root_type.types.to_mut().retain(|t| !matches!(t, TAtomic::Array(TArray::Keyed(_))));
    }

    if collection_types.is_empty() {
        return root_type;
    }

    let collection_type =
        TUnion::from_vec(combiner::combine(collection_types, context.codebase, context.settings.combiner_options()));

    let mut result = add_union_type(
        root_type,
        &collection_type,
        context.codebase,
        context.settings.combiner_options().with_overwrite_empty_array(),
    );

    if key_type.is_none() || mark_non_empty {
        for atomic in result.types.to_mut().iter_mut() {
            match atomic {
                TAtomic::Array(TArray::List(list)) => list.non_empty = true,
                TAtomic::Array(TArray::Keyed(keyed)) => keyed.non_empty = true,
                _ => {}
            }
        }
    }

    result
}

fn get_created_root_type<A>(
    context: &Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    root_array_expression: &Expression<'_>,
) -> Option<TUnion>
where
    A: Arena,
{
    let Expression::Variable(Variable::Direct(variable)) = root_array_expression else {
        return None;
    };

    let variable_id = word(variable.name);
    match block_context.locals.get(&variable_id) {
        None if !block_context.variables_possibly_in_scope.contains(&variable_id) => Some(get_empty_keyed_array()),
        Some(existing_type) if existing_type.possibly_undefined() || existing_type.possibly_undefined_from_try() => {
            let mut defined_type = (**existing_type).clone();
            defined_type.set_possibly_undefined(false, Some(false));

            Some(combine_union_types(
                &defined_type,
                &get_empty_keyed_array(),
                context.codebase,
                context.settings.combiner_options(),
            ))
        }
        _ => None,
    }
}

pub(crate) fn analyze_nested_array_assignment<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    mut array_target_expressions: Vec<ArrayTarget<'ast, 'arena>>,
    assign_value_type: &TUnion,
    root_var_id: Option<Word>,
    root_type: &mut Rc<TUnion>,
    last_array_expr_type: &mut Rc<TUnion>,
    written_keys: &mut Vec<WrittenKeys>,
) -> Result<Option<&'ast Expression<'arena>>, AnalysisError>
where
    A: Arena,
{
    let mut var_id_additions: Vec<String> = Vec::new();
    let mut last_array_expression_index = None;
    let mut extended_var_id: Option<Word> = None;
    let mut parent_var_id: Option<Word> = None;
    let mut full_var_id = true;
    let mut unresolved_member_key = false;

    array_target_expressions.reverse();
    for (i, array_target) in array_target_expressions.iter().copied().enumerate() {
        let mut array_target_index_type = None;

        if let Some(index) = array_target.get_index() {
            // For compound assignments (`+=`, `.=`, etc.) the index was already
            // analyzed during the synthetic binary evaluation. Skip re-analysis
            // when the type is available to avoid duplicate issue reporting.
            if artifacts.get_expression_type(&index).is_none() {
                let was_inside_general_use = block_context.flags.inside_general_use();
                block_context.flags.set_inside_general_use(true);
                index.analyze(context, block_context, artifacts)?;
                block_context.flags.set_inside_general_use(was_inside_general_use);
            }

            let index_type = get_written_key_type(artifacts, index);
            if matches!(index, Expression::Access(Access::ClassConstant(_) | Access::StaticProperty(_)))
                && index_type.as_ref().is_none_or(|index_type| index_type.is_mixed() || index_type.is_never())
            {
                unresolved_member_key = true;
            }

            array_target_index_type =
                if let Some(index_type) = index_type { Some(index_type) } else { Some(Rc::new(get_arraykey())) };

            var_id_additions.push(
                if !matches!(index, Expression::UnaryPostfix(_))
                    && let Some(index_expression_id) = get_index_id(
                        index,
                        block_context.scope.get_class_like_name(),
                        context.resolved_names,
                        Some(context.codebase),
                    )
                {
                    format!("[{index_expression_id}]")
                } else {
                    full_var_id = false;

                    "[-unknown-]".to_string()
                },
            );
        } else {
            var_id_additions.push("[-unknown-]".to_string());
            full_var_id = false;
        }

        let Some(mut array_expression_type) = artifacts.get_rc_expression_type(array_target.get_array()).cloned()
        else {
            return Ok(array_target.get_index());
        };

        let loop_placeholder = parent_var_id
            .and_then(|parent_var_id| block_context.locals.get(&parent_var_id))
            .filter(|scoped_type| is_isset_from_loop_mixed(Some(scoped_type)))
            .cloned();

        if let Some(loop_placeholder) = loop_placeholder {
            artifacts.set_rc_expression_type(array_target.get_array(), Rc::clone(&loop_placeholder));
            array_expression_type = loop_placeholder;
        } else if array_expression_type.is_never() {
            let atomic = wrap_atomic(TAtomic::Array(TArray::Keyed(TKeyedArray {
                known_items: None,
                parameters: None,
                non_empty: false,
                known_non_list: false,
            })));

            array_expression_type = Rc::new(atomic);

            artifacts.set_rc_expression_type(array_target.get_array(), Rc::clone(&array_expression_type));
        } else if let Some(parent_var_id) = parent_var_id
            && let Some(scoped_type) = block_context.locals.get(&parent_var_id).cloned()
        {
            artifacts.set_rc_expression_type(array_target.get_array(), Rc::clone(&scoped_type));
            array_expression_type = scoped_type;
        }

        let new_index_type = array_target_index_type.unwrap_or_else(|| Rc::new(get_non_negative_int()));

        let is_last = i == array_target_expressions.len() - 1;

        block_context.flags.set_inside_assignment(true);

        let array_expr_type = get_array_target_type_given_index(
            context,
            block_context,
            array_target.span(),
            array_target.get_array().span(),
            array_target.get_index().map(mago_span::HasSpan::span),
            &array_expression_type,
            &new_index_type,
            true,
            extended_var_id,
            if is_last { Some(assign_value_type) } else { None },
            false,
        );

        block_context.flags.set_inside_assignment(false);

        let array_expr_type = Rc::new(if is_last {
            assign_value_type.clone()
        } else if array_target.get_index().is_none() {
            get_empty_keyed_array()
        } else if array_expr_type.possibly_undefined() && may_lack_known_item(&array_expression_type, &new_index_type) {
            let mut defined_type = array_expr_type;
            defined_type.set_possibly_undefined(false, Some(false));

            combine_union_types(
                &defined_type,
                &get_empty_keyed_array(),
                context.codebase,
                context.settings.combiner_options(),
            )
        } else {
            array_expr_type
        });
        artifacts.set_rc_expression_type(&array_target, Rc::clone(&array_expr_type));

        artifacts.set_rc_expression_type(array_target.get_array(), Rc::clone(&array_expression_type));

        if let Some(root_var_id) = &root_var_id {
            let combined = format!("{}{}", root_var_id, var_id_additions.join(""));
            extended_var_id = Some(mago_word::word(&combined));

            if let Some(parent_var_id) = &parent_var_id {
                if full_var_id && !unresolved_member_key && has_variable_key(parent_var_id.as_bytes()) {
                    block_context.locals.insert(*parent_var_id, array_expression_type);
                    block_context.possibly_assigned_variable_ids.insert(*parent_var_id);
                }
            } else {
                *root_type = Rc::clone(&array_expression_type);

                block_context.locals.insert(*root_var_id, array_expression_type);
                block_context.possibly_assigned_variable_ids.insert(*root_var_id);
            }
        }

        *last_array_expr_type = array_expr_type;
        last_array_expression_index = array_target.get_index();

        parent_var_id = extended_var_id;
    }

    array_target_expressions.reverse();

    let first_array_target = &array_target_expressions.remove(0);

    if let Some(root_var_id) = &root_var_id
        && artifacts
            .get_expression_type(first_array_target.get_array())
            .is_some_and(|array_type| !array_type.has_object_type())
    {
        let combined = format!("{}{}", root_var_id, var_id_additions.join(""));
        let extended_var_id = mago_word::word(&combined);

        if full_var_id && !unresolved_member_key && has_variable_key(extended_var_id.as_bytes()) {
            block_context.locals.insert(extended_var_id, Rc::clone(last_array_expr_type));
            block_context.possibly_assigned_variable_ids.insert(extended_var_id);
        }
    }

    var_id_additions.pop();

    for (i, array_target) in array_target_expressions.iter().enumerate() {
        let mut array_expr_type = artifacts.get_expression_type(array_target).cloned().unwrap_or_else(get_mixed);
        let keeps_bools = i == 0 && array_expr_type.has_string();
        drop_offset_write_failures(context, &mut array_expr_type, keeps_bools);

        let index_type = last_array_expression_index.and_then(|index| get_written_key_type(artifacts, index));

        let key_values =
            if let Some(index_type) = index_type.as_ref() { get_index_literal_types(index_type) } else { vec![] };
        let definite = writes_every_key(block_context, &key_values, last_array_expression_index);

        let array_expr_id =
            get_block_expression_id(array_target.get_array(), context, block_context).map(|var_var_id| {
                let combined = format!("{}{}", var_var_id, unsafe {
                    // SAFETY: This is safe because we can guarantee `var_id_additions` is not empty,
                    // so `last()` will always return `Some`.
                    var_id_additions.last().unwrap_unchecked()
                });
                mago_word::word(&combined)
            });

        let keys = (key_values, index_type, definite);
        array_expr_type =
            write_under_keys(context, array_expr_type, last_array_expr_type, &keys, written_keys, assign_value_type);

        if i == 0 && array_expr_type.has_string() {
            array_expr_type = write_string_offset(array_expr_type, keys.1.as_deref(), assign_value_type);
        }

        written_keys.push(keys);

        *last_array_expr_type = Rc::new(array_expr_type);
        last_array_expression_index = array_target.get_index();

        if let Some(array_expr_id) = &array_expr_id
            && !has_postfix_key(array_target.get_array())
            && (memchr::memmem::find(array_expr_id.as_bytes(), b"[$").is_some()
                || (!unresolved_member_key && has_variable_key(array_expr_id.as_bytes())))
        {
            block_context.locals.insert(*array_expr_id, Rc::clone(last_array_expr_type));
            block_context.possibly_assigned_variable_ids.insert(*array_expr_id);
        }

        let array_type =
            artifacts.get_rc_expression_type(array_target.get_array()).cloned().unwrap_or_else(|| Rc::new(get_mixed()));

        let is_first = i == array_target_expressions.len() - 1;

        if is_first {
            *root_type = array_type;
        } else {
            artifacts.set_rc_expression_type(array_target.get_array(), array_type);
        }

        var_id_additions.pop();
    }

    Ok(last_array_expression_index)
}

/// Whether a shape in `array_type` lists the literal `index_type` as optional, or is sealed and does not list it.
fn may_lack_known_item(array_type: &TUnion, index_type: &TUnion) -> bool {
    let Some(keys) = index_type.types.iter().map(TAtomic::to_array_key).collect::<Option<Vec<_>>>() else {
        return false;
    };

    keys.iter().any(|key| {
        array_type.types.iter().any(|atomic| match atomic {
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: Some(items), parameters, .. })) => {
                items.get(key).map_or(parameters.is_none(), |(optional, _)| *optional)
            }
            TAtomic::Array(TArray::List(TList { known_elements: Some(elements), element_type, .. })) => match key {
                ArrayKey::Integer(index) => usize::try_from(*index)
                    .ok()
                    .and_then(|index| elements.get(&index))
                    .map_or(element_type.is_never(), |(optional, _)| *optional),
                _ => false,
            },
            _ => false,
        })
    })
}

/// Whether an access id has an offset that depends on a variable, such as `[$i]`, `[$i + 1]` or `[(int) $b]`.
fn has_postfix_key(expression: &Expression<'_>) -> bool {
    matches!(expression.unparenthesized(), Expression::ArrayAccess(access)
        if matches!(access.index, Expression::UnaryPostfix(_)) || has_postfix_key(access.array))
}

fn has_variable_key(id: &[u8]) -> bool {
    memchr::memmem::find(id, b"[$").is_some()
        || memchr::memmem::find(id, b"[(int) ").is_some()
        || memchr::memchr_iter(b'[', id).any(|start| {
            id[start + 1..]
                .split(|byte| *byte == b']')
                .next()
                .is_some_and(|key| memchr::memmem::find(key, b"::").is_some())
        })
}

fn writes_every_key(block_context: &BlockContext<'_>, key_values: &[TAtomic], index: Option<&Expression<'_>>) -> bool {
    key_values.len() == 1
        || index.and_then(get_root_expression_id).is_some_and(|id| block_context.foreach_variables.contains(&id))
}

fn get_index_literal_types(expression_index_type: &TUnion) -> Vec<TAtomic> {
    let mut valid_offset_types = vec![];
    for single_atomic in expression_index_type.types.as_ref() {
        if let TAtomic::GenericParameter(parameter) = single_atomic {
            let bound_literals = get_index_literal_types(&parameter.constraint);
            if bound_literals.is_empty() {
                return vec![];
            }

            valid_offset_types.extend(bound_literals);
            continue;
        }

        if let TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Literal { value })) = single_atomic {
            valid_offset_types.push(TAtomic::Scalar(TScalar::literal_string(*value)));
            continue;
        }

        if !single_atomic.is_literal_int() && !single_atomic.is_known_literal_string() {
            return vec![];
        }

        valid_offset_types.push(single_atomic.clone());
    }

    valid_offset_types
}

fn report_array_append_overflow<A>(context: &mut Context<'_, '_, A>, target_span: mago_span::Span, possibly: bool)
where
    A: Arena,
{
    let issue = if possibly {
        Issue::warning("Appending to this array may fail at runtime: it can already hold an entry at `PHP_INT_MAX`.")
            .with_annotation(
                Annotation::primary(target_span).with_message(
                    "Appending here would overflow the next integer key if the `PHP_INT_MAX` entry is set.",
                ),
            )
            .with_help("Guard the append with `array_key_exists(PHP_INT_MAX, ...)`, or assign at an explicit key.")
    } else {
        Issue::error("Appending to this array fails at runtime: it already holds an entry at `PHP_INT_MAX`.")
            .with_annotation(
                Annotation::primary(target_span).with_message("Appending here would overflow the next integer key."),
            )
            .with_help("Remove this append, or assign at an explicit key smaller than `PHP_INT_MAX`.")
    };

    let issue = issue.with_note(
        "PHP refuses to compute the next integer key when the largest key is `PHP_INT_MAX` and raises a fatal error.",
    );

    let code = if possibly { IssueCode::PossiblyArrayAppendOverflow } else { IssueCode::ArrayAppendOverflow };
    context.collector.report_with_code(code, issue);
}

/// `$string[$offset] = $value` writes the first byte of `$value` at `$offset`, padding with spaces
/// past the end; a negative offset counts from the end, and one before the start changes nothing.
fn write_string_offset(string_type: TUnion, offset_type: Option<&TUnion>, value_type: &TUnion) -> TUnion {
    const MAX_PADDED_LENGTH: usize = 1024;

    let offset = offset_type.and_then(TUnion::get_single_literal_int_value);
    let written = value_type.get_single_literal_string_value().and_then(|value| value.first().copied());
    let value_is_literal = value_type
        .types
        .iter()
        .all(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::String(TString { literal: Some(_), .. }))));

    let types = string_type
        .types
        .iter()
        .map(|atomic| {
            let TAtomic::Scalar(TScalar::String(string)) = atomic else {
                return atomic.clone();
            };

            if let (Some(TStringLiteral::Value(value)), Some(offset), Some(written)) =
                (&string.literal, offset, written)
            {
                let mut bytes = value.as_bytes().to_vec();
                let position =
                    if offset < 0 { i64::try_from(bytes.len()).ok().map(|len| len + offset) } else { Some(offset) };
                match position.and_then(|position| usize::try_from(position).ok()) {
                    None => return atomic.clone(),
                    Some(position) if position < bytes.len() => bytes[position] = written,
                    Some(position) if position < MAX_PADDED_LENGTH => {
                        bytes.resize(position, b' ');
                        bytes.push(written);
                    }
                    Some(_) => return TAtomic::Scalar(TScalar::String(TString::non_empty())),
                }

                return TAtomic::Scalar(TScalar::String(TString::known_literal(word(&bytes))));
            }

            let keeps_case = |has_case: fn(&TString) -> bool| {
                value_type
                    .types
                    .iter()
                    .all(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::String(value)) if has_case(value)))
            };
            let casing = match string.casing {
                TStringCasing::Lowercase if keeps_case(TString::is_lowercase) => TStringCasing::Lowercase,
                TStringCasing::Uppercase if keeps_case(TString::is_uppercase) => TStringCasing::Uppercase,
                _ => TStringCasing::Unspecified,
            };

            let literal = (string.literal.is_some() && value_is_literal).then_some(TStringLiteral::Unspecified);
            TAtomic::Scalar(TScalar::String(TString::new(literal, false, false, true, false, casing)))
        })
        .collect();

    TUnion::from_vec(types)
}
