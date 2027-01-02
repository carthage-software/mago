//! TODO(azjezz): this whole file needs a re-write. it is a mess (ref #1569)

use mago_allocator::Arena;
use std::borrow::Cow;
use std::sync::Arc;

use mago_word::Word;
use mago_word::word;

use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::add_union_type_preserving_array_shapes;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::is_certain_item;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::derived::TDerived;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator::can_expression_types_be_identical;
use mago_codex::ttype::comparator::union_comparator::is_contained_by;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::expander::expand_union;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_callable_string;
use mago_codex::ttype::get_int;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_mixed_maybe_from_loop;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::get_non_negative_int;
use mago_codex::ttype::get_null;
use mago_codex::ttype::get_specialized_template_type;
use mago_codex::ttype::get_string;
use mago_codex::ttype::get_undefined_null;
use mago_codex::ttype::integer_string_keys_as_int;
use mago_codex::ttype::intersect_read_types;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::Span;
use mago_syntax::cst::ArrayAccess;
use mago_syntax::cst::ArrayAppend;
use mago_syntax::cst::Expression;

use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::scope::var_has_root;
use crate::reconciler::simple_assertion_reconciler::get_callable_array_shape;

#[derive(Debug, Clone, Copy)]
pub enum ArrayTarget<'ast, 'arena> {
    Access(&'ast ArrayAccess<'arena>),
    Append(&'ast ArrayAppend<'arena>),
}

fn accumulate_value_type(
    value_type: &mut Option<TUnion>,
    new_type: TUnion,
    codebase: &CodebaseMetadata,
    preserve_array_shapes: bool,
) {
    *value_type = Some(match value_type.take() {
        Some(existing_type) => add_array_access_union_type(existing_type, &new_type, codebase, preserve_array_shapes),
        None => new_type,
    });
}

fn add_array_access_union_type(
    existing_type: TUnion,
    new_type: &TUnion,
    codebase: &CodebaseMetadata,
    preserve_array_shapes: bool,
) -> TUnion {
    if preserve_array_shapes {
        add_union_type_preserving_array_shapes(existing_type, new_type, codebase, CombinerOptions::default())
    } else {
        add_union_type(existing_type, new_type, codebase, CombinerOptions::default())
    }
}

impl<'ast, 'arena> ArrayTarget<'ast, 'arena> {
    #[inline]
    pub const fn get_array(&self) -> &'ast Expression<'arena> {
        match self {
            ArrayTarget::Access(array_access) => array_access.array,
            ArrayTarget::Append(array_append) => array_append.array,
        }
    }

    #[inline]
    pub const fn get_index(&self) -> Option<&'ast Expression<'arena>> {
        match self {
            ArrayTarget::Access(array_access) => Some(array_access.index),
            ArrayTarget::Append(_) => None,
        }
    }
}

mago_span::span_of_variants!(ArrayTarget<'_, '_>, Access, Append);

impl<'ast, 'arena> From<&'ast ArrayAccess<'arena>> for ArrayTarget<'ast, 'arena> {
    fn from(array_access: &'ast ArrayAccess<'arena>) -> Self {
        ArrayTarget::Access(array_access)
    }
}

impl<'ast, 'arena> From<&'ast ArrayAppend<'arena>> for ArrayTarget<'ast, 'arena> {
    fn from(array_append: &'ast ArrayAppend<'arena>) -> Self {
        ArrayTarget::Append(array_append)
    }
}

/// The index PHP uses on an array or a string for a float: the int `(int)` gives (`1.5` is `1`, `INF` is `0`).
/// Whether a value of this type may be read at an offset, so another part of a union without offsets is only
/// possibly invalid.
fn may_have_offsets(atomic: &TAtomic) -> bool {
    match atomic {
        TAtomic::Array(_)
        | TAtomic::Object(_)
        | TAtomic::Mixed(_)
        | TAtomic::Null
        | TAtomic::Void
        | TAtomic::Callable(_)
        | TAtomic::Derived(_) => true,
        TAtomic::Scalar(scalar) => {
            scalar.is_any_string() || matches!(scalar, TScalar::ArrayKey | TScalar::Numeric | TScalar::Generic)
        }
        TAtomic::GenericParameter(parameter) => parameter.constraint.types.iter().any(may_have_offsets),
        _ => false,
    }
}

pub(crate) fn with_float_keys_as_ints(index_type: &TUnion) -> Cow<'_, TUnion> {
    if !index_type.types.iter().any(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::Float(_) | TScalar::Numeric))) {
        return Cow::Borrowed(index_type);
    }

    let mut atomics: Vec<TAtomic> = Vec::with_capacity(index_type.types.len() + 1);
    let mut push = |atomic: TAtomic| {
        if !atomics.contains(&atomic) {
            atomics.push(atomic);
        }
    };

    for atomic in index_type.types.iter() {
        match atomic {
            TAtomic::Scalar(TScalar::Float(float)) => push(TAtomic::Scalar(TScalar::Integer(float.to_int()))),
            TAtomic::Scalar(TScalar::Numeric) => {
                push(TAtomic::Scalar(TScalar::int()));
                push(TAtomic::Scalar(TScalar::numeric_string()));
            }
            _ => push(atomic.clone()),
        }
    }

    Cow::Owned(index_type.clone_with_types(atomics))
}

pub(crate) fn get_array_target_type_given_index<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    access_span: Span,
    access_array_span: Span,
    access_index_span: Option<Span>,
    array_like_type: &TUnion,
    index_type: &TUnion,
    in_assignment: bool,
    extended_var_id: Option<Word>,
    assign_value_type: Option<&TUnion>,
    is_array_like_nullsafe: bool,
) -> TUnion
where
    A: Arena,
{
    let mut has_valid_expected_index = false;

    let access_index_span = match access_index_span {
        Some(index) => index,
        None => access_span,
    };

    if array_like_type.is_never() || index_type.is_never() {
        let mut never = get_never();
        if array_like_type.possibly_undefined() {
            never.set_possibly_undefined(true, None);
        }

        return never;
    }

    let iterable_parts;
    let array_like_type = if array_like_type.types.iter().any(|atomic| matches!(atomic, TAtomic::Iterable(_))) {
        iterable_parts = TUnion::from_vec(
            array_like_type
                .types
                .iter()
                .flat_map(|atomic| match atomic {
                    TAtomic::Iterable(iterable) => {
                        let key_type = iterable.get_key_type().clone();
                        let value_type = iterable.get_value_type().clone();

                        vec![
                            TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                                Arc::new(key_type.clone()),
                                Arc::new(value_type.clone()),
                            ))),
                            TAtomic::Object(TObject::Named(
                                TNamedObject::new(word("Traversable"))
                                    .with_type_parameters(Some(vec![key_type, value_type])),
                            )),
                        ]
                    }
                    other => vec![other.clone()],
                })
                .collect(),
        );

        &iterable_parts
    } else {
        array_like_type
    };

    // A recursive alias stays an alias one level down: unfold it where it is read.
    let unfolded_aliases;
    let array_like_type = if array_like_type.types.iter().any(|atomic| matches!(atomic, TAtomic::Alias(_))) {
        let mut unfolded = array_like_type.clone();
        expand_union(context.codebase, &mut unfolded, &TypeExpansionOptions::default());
        unfolded_aliases = unfolded;

        &unfolded_aliases
    } else {
        array_like_type
    };

    let only_objects = array_like_type.types.iter().all(TAtomic::is_object_type);
    if index_type.is_null() && !index_type.is_keyed_array() && !only_objects {
        context.collector.report_with_code(
            IssueCode::NullArrayIndex,
            Issue::error(format!(
                "Cannot use `null` as an array index to access element{}.",
                match extended_var_id {
                    Some(var) => format!(" of variable {var}"),
                    None => String::new(),
                }
            ))
            .with_annotation(
                Annotation::primary(access_index_span).with_message("Index is `null` here.")
            )
            .with_note("Using `null` as an array key is equivalent to using an empty string `''`.")
            .with_help("Ensure the index is an integer or a string. If accessing the key `''` is intended, use an empty string explicitly."),
        );
    }

    if index_type.is_nullable() && !index_type.ignore_nullable_issues() && !only_objects {
        context.collector.report_with_code(
            IssueCode::PossiblyNullArrayIndex,
            Issue::warning(format!(
                "Possibly using `null` as an array index to access element{}.",
                match extended_var_id {
                    Some(var) => format!(" of variable {var}"),
                    None => String::new(),
                }
            ))
            .with_annotation(Annotation::primary(access_index_span).with_message("Index might be `null` here."))
            .with_note("Using `null` as an array key is equivalent to using an empty string `''`.")
            .with_note("The analysis indicates this index could be `null` at runtime.")
            .with_help("Ensure the index is always an integer or a string, potentially using checks or assertions before access."),
        );
    }

    if !in_assignment
        && index_type.is_falsable()
        && !index_type.is_false()
        && !index_type.ignore_falsable_issues()
        && array_like_type.types.iter().all(TAtomic::is_array)
    {
        context.collector.report_with_code(
            IssueCode::PossiblyFalseArrayIndex,
            Issue::warning(format!(
                "Possibly using `false` as an array index to access element{}.",
                match extended_var_id {
                    Some(var) => format!(" of variable {var}"),
                    None => String::new(),
                }
            ))
            .with_annotation(Annotation::primary(access_index_span).with_message("Index might be `false` here."))
            .with_note("PHP uses `false` as the key `0`, which is rarely the element meant.")
            .with_help("Check the index against `false` before using it, for example after `array_search()`."),
        );
    }

    let callable_parts = [get_callable_string().get_single_owned(), get_callable_array_shape()];
    let mut array_atomic_types = array_like_type.types.iter().collect::<Vec<_>>();

    let mut value_type = None;
    let mut reads_open_object_without_offsets = false;
    let short_circuit_null =
        is_array_like_nullsafe && array_like_type.has_nullsafe_null() && !array_like_type.is_null();
    let preserve_array_shapes = block_context.flags.inside_reference()
        || block_context.flags.inside_variable_reference()
        || (block_context.flags.inside_loop()
            && extended_var_id.is_some_and(|variable_id| {
                block_context
                    .references_in_scope
                    .get(&variable_id)
                    .is_some_and(|referenced| *referenced != variable_id && var_has_root(*referenced, variable_id))
            }));
    let object_index_type = index_type;
    let array_index_type = with_float_keys_as_ints(index_type);
    let index_type = array_index_type.as_ref();
    let mut expected_index_types = vec![];
    let mut has_union_key_mismatch = false; // Track if we're in a union where key exists in some but not all variants
    let mut reported_undefined_key = false;
    let mut lacks_item = false;
    while let Some(atomic_var_type) = array_atomic_types.pop() {
        if let TAtomic::Derived(TDerived::Intersection(intersection)) = atomic_var_type {
            array_atomic_types.extend(intersection.get_base_type().types.iter());

            continue;
        }

        if let TAtomic::GenericParameter(parameter) = atomic_var_type {
            array_atomic_types.extend(parameter.constraint.types.as_ref());

            continue;
        }

        // A callable is a string, an array or an object, and only the object part has no offsets.
        if let TAtomic::Callable(callable) = atomic_var_type
            && !callable.is_closure()
            && !in_assignment
        {
            array_atomic_types.extend(callable_parts.iter());

            if !block_context.flags.inside_isset() {
                let type_id = atomic_var_type.get_id();

                context.collector.report_with_code(
                    IssueCode::PossiblyInvalidArrayAccess,
                    Issue::warning(format!(
                        "Cannot perform array access on value of type `{type_id}` if it is an object."
                    ))
                    .with_annotation(Annotation::primary(access_array_span).with_message(format!(
                        "This callable (type `{type_id}`) may be a `Closure` or an invokable object."
                    )))
                    .with_note(
                        "A callable is a string, an array or an object, and an object cannot be used as an array.",
                    )
                    .with_help("Check that the callable is a string or an array before reading an offset of it."),
                );
            } else {
                // `isset()` on an offset of a `Closure` or an invokable object is `false`.
                let mut missing = get_null();
                missing.set_possibly_undefined(true, None);
                accumulate_value_type(&mut value_type, missing, context.codebase, preserve_array_shapes);
            }

            continue;
        }

        match atomic_var_type {
            TAtomic::Array(TArray::List(_)) => {
                let new_type = handle_array_access_on_list(
                    context,
                    block_context,
                    Some(access_span),
                    atomic_var_type,
                    index_type,
                    in_assignment,
                    &mut has_valid_expected_index,
                    &mut expected_index_types,
                    array_like_type,
                    &mut has_union_key_mismatch,
                );

                accumulate_value_type(&mut value_type, new_type, context.codebase, preserve_array_shapes);
            }
            TAtomic::Array(TArray::Keyed(_)) => {
                let mut possibly_undefined = false;
                let mut has_key_in_other_variant = false;
                let mut new_type = handle_array_access_on_keyed_array(
                    context,
                    block_context,
                    access_index_span,
                    atomic_var_type,
                    index_type,
                    in_assignment,
                    &mut has_valid_expected_index,
                    &mut possibly_undefined,
                    &mut lacks_item,
                    &mut expected_index_types,
                    array_like_type,
                    &mut has_key_in_other_variant,
                    &mut reported_undefined_key,
                    preserve_array_shapes,
                );

                new_type.set_possibly_undefined(possibly_undefined, None);

                if has_key_in_other_variant {
                    has_union_key_mismatch = true;
                }

                accumulate_value_type(&mut value_type, new_type, context.codebase, preserve_array_shapes);
            }
            TAtomic::Scalar(TScalar::String(_)) => {
                let mut new_type = handle_array_access_on_string(
                    context,
                    atomic_var_type.clone(),
                    index_type,
                    in_assignment,
                    &mut has_valid_expected_index,
                    &mut expected_index_types,
                );

                if block_context.flags.inside_isset()
                    && index_type.types.iter().all(|index| {
                        index.get_literal_string_value().is_some_and(|value| get_string_offset(value).is_none())
                    })
                {
                    new_type = get_null();
                    new_type.set_possibly_undefined(true, None);
                }

                accumulate_value_type(&mut value_type, new_type, context.codebase, preserve_array_shapes);
            }
            TAtomic::Mixed(mixed) if mixed.could_be_truthy_or_non_null() => {
                let new_type = handle_array_access_on_mixed(context, block_context, access_span, atomic_var_type);

                accumulate_value_type(&mut value_type, new_type, context.codebase, preserve_array_shapes);

                has_valid_expected_index = true;
            }
            TAtomic::Never => {
                let new_type = handle_array_access_on_mixed(context, block_context, access_span, atomic_var_type);

                accumulate_value_type(&mut value_type, new_type, context.codebase, preserve_array_shapes);

                has_valid_expected_index = true;
            }
            TAtomic::Null | TAtomic::Void => {
                if !short_circuit_null
                    && (!array_like_type.ignore_nullable_issues() || block_context.flags.inside_isset())
                    && (!in_assignment || block_context.flags.inside_reference())
                {
                    value_type = Some(add_optional_union_type(get_null(), value_type.as_ref(), context.codebase));
                }

                if !in_assignment
                    && !is_array_like_nullsafe
                    && !block_context.flags.inside_isset()
                    && !block_context.flags.inside_unset()
                    && !array_like_type.ignore_nullable_issues()
                {
                    if array_like_type.is_nullable() {
                        context.collector.report_with_code(
                            IssueCode::PossiblyNullArrayAccess,
                            Issue::warning("Cannot perform array access on possibly `null` value.")
                                .with_annotation(
                                    Annotation::primary(access_array_span)
                                        .with_message("The expression might be `null` here."),
                                )
                                .with_note(
                                    "Attempting to read an array index on `null` will result in a runtime error.",
                                )
                                .with_help(
                                    "Ensure the variable holds an array before accessing it, possibly by checking with `is_array()` or initializing it.",
                                ),
                        );
                    } else {
                        context.collector.report_with_code(
                            IssueCode::NullArrayAccess,
                            Issue::error("Cannot perform array access on `null`.")
                                .with_annotation(
                                    Annotation::primary(access_array_span)
                                        .with_message("The expression is `null` here."),
                                )
                                .with_note(
                                    "Attempting to read an array index on `null` will result in a runtime error.",
                                )
                                .with_help("Ensure the variable holds an array before accessing it."),
                        );
                    }
                }

                // Writing into `null` makes an array of it, and an array takes no object or array key.
                if !in_assignment
                    || index_type.types.iter().any(|atomic| !matches!(atomic, TAtomic::Object(_) | TAtomic::Array(_)))
                {
                    has_valid_expected_index = true;
                } else {
                    expected_index_types.push(get_arraykey());
                }
            }
            TAtomic::Scalar(TScalar::Bool(bool_scalar)) if bool_scalar.is_false() => {
                if !array_like_type.ignore_falsable_issues() && !in_assignment {
                    value_type = Some(add_optional_union_type(get_null(), value_type.as_ref(), context.codebase));
                }

                if !block_context.flags.inside_isset()
                    && !block_context.flags.inside_unset()
                    && !array_like_type.ignore_falsable_issues()
                {
                    if array_like_type.is_falsable() {
                        context.collector.report_with_code(
                            IssueCode::PossiblyFalseArrayAccess,
                            Issue::warning("Cannot perform array access on possibly `false` value.")
                                .with_annotation(
                                    Annotation::primary(access_array_span)
                                        .with_message("The expression might be `false` here."),
                                )
                                .with_note(
                                    "Attempting to read an array index on `false` will result in a runtime error.",
                                )
                                .with_help(
                                    "Ensure the variable holds an array before accessing it, possibly by checking with `is_array()` or `!== false`.",
                                ),
                        );
                    } else {
                        context.collector.report_with_code(
                            IssueCode::FalseArrayAccess,
                            Issue::error("Cannot perform array access on `false`.")
                                .with_annotation(
                                    Annotation::primary(access_array_span)
                                        .with_message("The expression is `false` here."),
                                )
                                .with_note(
                                    "Attempting to read an array index on `false` will result in a runtime error.",
                                )
                                .with_help("Ensure the variable holds an array before accessing it."),
                        );
                    }
                }

                has_valid_expected_index = true;
            }
            // A class name is a non-empty string.
            TAtomic::Scalar(TScalar::ClassLikeString(_)) if !in_assignment => {
                let new_type = handle_array_access_on_string(
                    context,
                    TAtomic::Scalar(TScalar::String(TString::non_empty())),
                    index_type,
                    false,
                    &mut has_valid_expected_index,
                    &mut expected_index_types,
                );

                accumulate_value_type(&mut value_type, new_type, context.codebase, preserve_array_shapes);
            }
            // An `array-key`, `numeric` or `scalar` may be a string, whose offset is a character;
            // its other parts read as `null` with a warning.
            TAtomic::Scalar(scalar @ (TScalar::ArrayKey | TScalar::Numeric | TScalar::Generic)) if !in_assignment => {
                let string_part =
                    if matches!(scalar, TScalar::Numeric) { TString::numeric() } else { TString::general() };
                let new_type = handle_array_access_on_string(
                    context,
                    TAtomic::Scalar(TScalar::String(string_part)),
                    index_type,
                    false,
                    &mut has_valid_expected_index,
                    &mut expected_index_types,
                );

                accumulate_value_type(&mut value_type, new_type, context.codebase, preserve_array_shapes);
                accumulate_value_type(&mut value_type, get_null(), context.codebase, preserve_array_shapes);

                if !block_context.flags.inside_isset() && !block_context.flags.inside_unset() {
                    let type_id = atomic_var_type.get_id();
                    context.collector.report_with_code(
                        IssueCode::PossiblyInvalidArrayAccess,
                        Issue::warning(format!("Cannot perform array access on the non-string part of `{type_id}`."))
                            .with_annotation(
                                Annotation::primary(access_array_span)
                                    .with_message(format!("The expression is `{type_id}` here.")),
                            )
                            .with_note("Reading an offset of an `int`, `float` or `bool` gives `null` with a warning.")
                            .with_help("Ensure the value is a string or an array before accessing it."),
                    );
                }

                has_valid_expected_index = true;
            }
            TAtomic::Object(object @ (TObject::Named(_) | TObject::Enum(_))) => {
                let enum_object = match object {
                    TObject::Enum(enum_object) => {
                        Some(TAtomic::Object(TObject::Named(TNamedObject::new(enum_object.name))))
                    }
                    _ => None,
                };

                let new_type = handle_array_access_on_named_object(
                    context,
                    access_span,
                    enum_object.as_ref().unwrap_or(atomic_var_type),
                    object_index_type,
                    &mut has_valid_expected_index,
                    &mut expected_index_types,
                    assign_value_type,
                );

                reads_open_object_without_offsets |= assign_value_type.is_none()
                    && new_type.is_never()
                    && atomic_var_type
                        .get_object_or_enum_name()
                        .is_some_and(|name| context.codebase.is_inheritable(name.as_bytes()));

                value_type = Some(add_optional_union_type(new_type, value_type.as_ref(), context.codebase));
            }
            _ => {
                // String with int index assignment is valid (character replacement),
                // and null-to-array auto-conversion is allowed in PHP.
                let is_allowed_in_assignment =
                    matches!(atomic_var_type, TAtomic::Scalar(TScalar::String(_)) | TAtomic::Null | TAtomic::Void);

                if !(block_context.flags.inside_isset()
                    || block_context.flags.inside_unset()
                    || (in_assignment && is_allowed_in_assignment))
                {
                    let type_id = atomic_var_type.get_id();

                    if array_like_type.types.iter().any(may_have_offsets) {
                        context.collector.report_with_code(
                            IssueCode::PossiblyInvalidArrayAccess,
                            Issue::warning(format!("Cannot perform array access on value of type `{type_id}`."))
                                .with_annotation(
                                    Annotation::primary(access_array_span)
                                        .with_message(format!("The expression might be `{type_id}` here.")),
                                )
                                .with_note(
                                    "Attempting to use a scalar value as an array will result in a runtime error.",
                                )
                                .with_help("Ensure the variable holds an array before accessing it."),
                        );
                    } else {
                        context.collector.report_with_code(
                            IssueCode::InvalidArrayAccess,
                            Issue::error(format!("Cannot perform array access on value of type `{type_id}`."))
                                .with_annotation(
                                    Annotation::primary(access_array_span)
                                        .with_message(format!("The expression is `{type_id}` here.")),
                                )
                                .with_note(
                                    "Attempting to use a scalar value as an array will result in a runtime error.",
                                )
                                .with_help("Ensure the variable holds an array before accessing it."),
                        );
                    }
                } else if block_context.flags.inside_isset()
                    && !in_assignment
                    && matches!(
                        atomic_var_type,
                        TAtomic::Scalar(TScalar::Integer(_) | TScalar::Float(_) | TScalar::Bool(_))
                    )
                {
                    value_type = Some(add_optional_union_type(get_null(), value_type.as_ref(), context.codebase));
                }

                has_valid_expected_index = true;
            }
        }
    }

    if reads_open_object_without_offsets
        && value_type.as_ref().is_none_or(|value_type: &TUnion| value_type.is_never() || value_type.is_null())
    {
        value_type = Some(get_mixed());
    }

    if lacks_item && value_type.as_ref().is_some_and(TUnion::is_never) {
        value_type = Some(get_undefined_null());
    }

    if in_assignment
        && index_type.types.iter().all(|atomic| matches!(atomic, TAtomic::Mixed(_)) || atomic.is_templated_as_mixed())
        && !index_type.types.is_empty()
        && has_valid_expected_index
        && (array_like_type.has_array() || array_like_type.is_null() || array_like_type.is_mixed())
        && !index_type.types.iter().all(|atomic| is_key_template_of(atomic, array_like_type, context.codebase))
    {
        let index_type_str = index_type.get_id();
        let array_like_type_str = array_like_type.get_id();

        context.collector.report_with_code(
            IssueCode::MixedArrayIndex,
            Issue::error(format!(
                "Invalid index type `{index_type_str}` used in array assignment on `{array_like_type_str}`."
            ))
            .with_annotation(Annotation::primary(access_index_span).with_message(format!(
                "This index has type `{index_type_str}` which is not guaranteed to be a valid key."
            )))
            .with_note(
                "In PHP, array keys must be strings or integers. A `mixed` index may hold a value that cannot be used as an array key at runtime.",
            )
            .with_help("Ensure the index expression evaluates to a string or an integer."),
        );
    }

    if !has_valid_expected_index {
        let index_type_str = index_type.get_id();
        let array_like_type_str = array_like_type.get_id();
        let expected_index_types_str: Vec<String> = expected_index_types
            .iter()
            .flat_map(|union| union.types.as_ref())
            .map(|t| t.get_id().to_string())
            .collect();

        let expected_types_list = if let Some(last_index_str) = expected_index_types_str.last() {
            if expected_index_types_str.len() == 1 {
                format!("`{last_index_str}`")
            } else {
                let rest = &expected_index_types_str[..expected_index_types_str.len() - 1];
                format!("`{}` or `{}`", rest.join("`, `"), last_index_str)
            }
        } else {
            "an expected type".to_string()
        };

        if index_type.is_mixed() {
            let note_text = if expected_index_types_str.len() == 1 {
                format!("The index for this type must be `{expected_types_list}`.")
            } else {
                format!("The index for this type must be one of: {expected_types_list}.")
            };

            let help_text = if expected_index_types_str.len() == 1 {
                format!("Ensure the index expression evaluates to `{expected_types_list}`.")
            } else {
                format!("Ensure the index expression evaluates to one of the expected types: {expected_types_list}.")
            };

            context.collector.report_with_code(
                IssueCode::MixedArrayIndex,
                Issue::error(format!(
                    "Invalid index type `{index_type_str}` used for array access on `{array_like_type_str}`."
                ))
                .with_annotation(Annotation::primary(access_index_span).with_message(format!(
                    "This index has type `{index_type_str}` which is not guaranteed to be a valid key."
                )))
                .with_note(note_text)
                .with_help(help_text),
            );
        } else if index_type.has_array_key_like() && array_like_type.is_array() {
            context.collector.report_with_code(
                IssueCode::MismatchedArrayIndex,
                Issue::error(format!(
                    "Invalid array key type: `{index_type_str}` is not a valid key for this array."
                ))
                .with_annotation(
                    Annotation::primary(access_index_span)
                        .with_message(format!("This key has type `{index_type_str}`..."))
                )
                .with_annotation(
                    Annotation::secondary(access_array_span)
                        .with_message(format!("...but this array (type `{array_like_type_str}` ) has a more specific key type."))
                )
                .with_note(
                    "While the provided key is a valid array key type in general (an `int` or `string`), it is not compatible with the specific key type expected by this array."
                )
                .with_help(
                    "Check the array's definition (e.g., in a docblock) to see what key type it expects. It might expect only `int` keys for a list, or specific `string` keys for a shape."
                ),
            );
        } else if !(block_context.flags.inside_isset() && array_like_type.is_string() && index_type.is_string()) {
            let note_text = if expected_index_types_str.len() == 1 {
                format!("The only valid index type for `{array_like_type_str}` is {expected_types_list}.")
            } else {
                format!("Valid index types for `{array_like_type_str}` are: {expected_types_list}.")
            };

            let help_text = if expected_index_types_str.len() == 1 {
                format!("Ensure the index expression evaluates to {expected_types_list}.")
            } else {
                format!("Ensure the index expression evaluates to one of the expected types: {expected_types_list}.")
            };

            context.collector.report_with_code(
                IssueCode::InvalidArrayIndex,
                Issue::error(format!(
                    "Invalid index type `{index_type_str}` used for array access on `{array_like_type_str}`."
                ))
                .with_annotation(
                    Annotation::primary(access_index_span)
                        .with_message(format!("Type `{index_type_str}` cannot be used as an index here.")),
                )
                .with_note(note_text)
                .with_help(help_text),
            );
        }
    }

    match value_type {
        Some(mut value_type) => {
            if array_like_type.possibly_undefined() {
                value_type.set_possibly_undefined(true, None);
            }
            if array_like_type.possibly_undefined_from_try() {
                value_type.set_possibly_undefined_from_try(true);
            }
            if array_like_type.ignore_falsable_issues() {
                value_type.set_ignore_falsable_issues(true);
            }

            if is_array_like_nullsafe {
                let value_can_be_null = value_type.can_be_null();
                value_type = value_type.as_nullable();
                if short_circuit_null && !value_can_be_null {
                    value_type.set_nullsafe_null(true);
                }
            }

            // Report warning for possibly undefined array keys when accessing union types
            // Only report if we detected that some variants have the key while others don't
            if has_union_key_mismatch
                && !block_context.flags.inside_isset()
                && !block_context.flags.inside_unset()
                && !in_assignment
            {
                // Determine if this is likely a string or integer key based on the index type
                let is_likely_string_key =
                    index_type.types.iter().any(|t| matches!(t, TAtomic::Scalar(TScalar::String(_))));

                if is_likely_string_key {
                    context.collector.report_with_code(
                        IssueCode::PossiblyUndefinedStringArrayIndex,
                        Issue::warning(format!(
                            "Possibly undefined array key accessed on `{}`.",
                            array_like_type.get_id()
                        ))
                        .with_annotation(
                            Annotation::primary(access_index_span)
                                .with_message("Key might not exist.")
                        )
                        .with_note(
                            "The key exists in some but not all variants of the union type."
                        )
                        .with_help(
                            "Ensure the key exists before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing keys."
                        ),
                    );
                } else {
                    context.collector.report_with_code(
                        IssueCode::PossiblyUndefinedIntArrayIndex,
                        Issue::warning(format!(
                            "Possibly undefined array index accessed on `{}`.",
                            array_like_type.get_id()
                        ))
                        .with_annotation(
                            Annotation::primary(access_index_span)
                                .with_message("Index might not exist.")
                        )
                        .with_note(
                            "The index exists in some but not all variants of the union type."
                        )
                        .with_help(
                            "Ensure the index exists before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing indices."
                        ),
                    );
                }
            }

            value_type
        }
        None if in_assignment
            && !block_context.flags.inside_reference()
            && array_like_type
                .types
                .iter()
                .all(|atomic| matches!(atomic, TAtomic::Null | TAtomic::Void) || atomic.is_false()) =>
        {
            get_never()
        }
        None => get_mixed(),
    }
}

/// An array or object used as an array offset throws a `TypeError`.
fn can_throw_as_offset(index_type: &TUnion) -> bool {
    index_type
        .types
        .iter()
        .any(|atomic| matches!(atomic, TAtomic::Array(_) | TAtomic::Object(_) | TAtomic::Iterable(_)))
}

fn with_integer_string_keys(index_type: &TUnion) -> Cow<'_, TUnion> {
    integer_string_keys_as_int(index_type).map_or(Cow::Borrowed(index_type), Cow::Owned)
}

pub(crate) fn may_be_integer_string(atomic: &TAtomic) -> bool {
    match atomic {
        TAtomic::Scalar(TScalar::String(string)) => string.get_decimal_int().is_none(),
        TAtomic::GenericParameter(parameter) => parameter.constraint.types.iter().any(may_be_integer_string),
        _ => false,
    }
}

fn is_key_type_reachable_by_index<A>(context: &Context<'_, '_, A>, key_type: &TUnion, index_type: &TUnion) -> bool
where
    A: Arena,
{
    index_type.types.iter().any(TAtomic::is_mixed)
        || key_type.types.iter().any(|key_atomic| {
            let key_type = wrap_atomic(key_atomic.clone());

            is_contained_by(context.codebase, &key_type, index_type, true, false, false, &mut ComparisonResult::new())
                || key_type.is_any_string()
                    && can_expression_types_be_identical(context.codebase, &key_type, index_type, false, false)
        })
}

fn may_hold_key(atomic: &TAtomic, key: &ArrayKey) -> bool {
    match atomic {
        TAtomic::Array(TArray::Keyed(array)) => {
            array.get_generic_parameters().is_some()
                || array.get_known_items().is_some_and(|items| items.contains_key(key))
        }
        TAtomic::Array(TArray::List(list)) => {
            key.get_integer().and_then(|index| usize::try_from(index).ok()).is_some_and(|index| {
                !list.element_type.is_never()
                    || list.known_elements.as_deref().is_some_and(|elements| elements.contains_key(&index))
            })
        }
        TAtomic::GenericParameter(parameter) => {
            parameter.constraint.types.iter().any(|atomic| may_hold_key(atomic, key))
        }
        TAtomic::Null | TAtomic::Void => false,
        TAtomic::Scalar(_) | TAtomic::Callable(_) => key.is_integer() && may_have_offsets(atomic),
        _ => may_have_offsets(atomic),
    }
}

pub(crate) fn may_lack_checked_item(container: &TUnion, key: &ArrayKey) -> bool {
    let is_unproven = |(_, value): &(bool, TUnion)| value.unproven_item();

    container.types.iter().any(|atomic| match atomic {
        TAtomic::Array(TArray::Keyed(array)) => {
            array.known_items.as_ref().and_then(|items| items.get(key)).is_none_or(is_unproven)
        }
        TAtomic::Array(TArray::List(list)) => {
            let Some(index) = key.get_integer().and_then(|index| usize::try_from(index).ok()) else {
                return true;
            };

            let elements = list.known_elements.as_ref();
            let is_proven = (index == 0 && list.non_empty)
                || list.known_count.is_some_and(|count| index < count)
                || elements
                    .is_some_and(|elements| elements.range(index..).any(|(_, element)| is_certain_item(element)));

            !is_proven && elements.and_then(|elements| elements.get(&index)).is_none_or(is_unproven)
        }
        _ => false,
    })
}

pub(crate) fn has_unproven_items(container: &TUnion) -> bool {
    container.types.iter().any(|atomic| match atomic {
        TAtomic::Array(TArray::Keyed(array)) => {
            array.known_items.iter().flat_map(|items| items.values()).any(|(_, value)| value.unproven_item())
        }
        TAtomic::Array(TArray::List(list)) => {
            list.known_elements.iter().flat_map(|elements| elements.values()).any(|(_, value)| value.unproven_item())
        }
        _ => false,
    })
}

pub(crate) fn make_unproven_items_optional(container: &mut TUnion) {
    if !has_unproven_items(container) {
        return;
    }

    let make_optional = |(optional, value): &mut (bool, TUnion)| {
        *optional |= value.unproven_item();
        value.set_unproven_item(false);
    };

    for atomic in container.types.to_mut() {
        match atomic {
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: Some(items), .. })) => {
                Arc::make_mut(items).values_mut().for_each(make_optional);
            }
            TAtomic::Array(TArray::List(TList { known_elements: Some(elements), .. })) => {
                Arc::make_mut(elements).values_mut().for_each(make_optional);
            }
            _ => {}
        }
    }
}

pub(crate) fn as_possibly_undefined(value: &TUnion) -> TUnion {
    let mut value = value.clone();
    value.set_possibly_undefined(true, None);

    value
}

fn report_impossible_isset<A>(context: &mut Context<'_, '_, A>, span: Span, key: &ArrayKey, array_id: Word)
where
    A: Arena,
{
    context.collector.report_with_code(
        IssueCode::ImpossibleNonnullEntryCheck,
        Issue::warning(format!("Impossible `isset` check on key `{key}` accessed on `{array_id}`."))
            .with_annotation(
                Annotation::primary(span).with_message(format!("`isset` on key `{key}` will always be false here.")),
            )
            .with_note(format!(
                "The analysis determined that the key `{key}` definitely does not exist in this array, so checking `isset` is unnecessary."
            ))
            .with_help("Remove the redundant `isset` check."),
    );
}

pub(crate) fn drop_ignored_parts(value: &mut TUnion) {
    let (ignores_null, ignores_false) = (value.ignore_nullable_issues(), value.ignore_falsable_issues());
    let is_ignored = |atomic: &TAtomic| ignores_null && atomic.is_null() || ignores_false && atomic.is_false();
    if value.types.iter().any(is_ignored) && !value.types.iter().all(is_ignored) {
        value.types.to_mut().retain(|atomic| !is_ignored(atomic));
    }
}

pub(crate) fn handle_array_access_on_list<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    span: Option<Span>,
    list: &TAtomic,
    dim_type: &TUnion,
    in_assignment: bool,
    has_valid_expected_index: &mut bool,
    expected_index_types: &mut Vec<TUnion>,
    array_like_type: &TUnion,
    key_in_other_variant: &mut bool,
) -> TUnion
where
    A: Arena,
{
    let expected_key_type = if in_assignment {
        get_arraykey()
    } else if context.settings.strict_list_index_checks {
        get_non_negative_int()
    } else {
        get_int()
    };

    let dim_type = &*with_integer_string_keys(dim_type);

    let mut union_comparison_result = ComparisonResult::new();
    let index_type_contained_by_expected = is_contained_by(
        context.codebase,
        dim_type,
        &expected_key_type,
        true,
        false,
        false,
        &mut union_comparison_result,
    );

    // Accept a wider index type (e.g., `array<1, T>` indexed by `int`) as long as the key type
    // is contained by the index type; the access is type-valid, even if the specific key may
    // not be present at runtime.
    let expected_contained_by_index = !index_type_contained_by_expected
        && !expected_key_type.is_never()
        && !can_throw_as_offset(dim_type)
        && is_key_type_reachable_by_index(context, &expected_key_type, dim_type);

    if index_type_contained_by_expected || expected_contained_by_index {
        *has_valid_expected_index = true;
    } else {
        expected_index_types.push(expected_key_type);
    }

    if let TAtomic::Array(TArray::List(TList { known_elements: Some(known_elements), element_type, .. })) = list {
        let mut type_param = Cow::Borrowed(element_type.as_ref());
        if let Some(val) = dim_type.get_single_literal_int_value() {
            let index = val as usize;

            if let Some((actual_possibly_undefined, actual_value)) = known_elements.get(&index) {
                *has_valid_expected_index = true;

                let mut resulting_type = actual_value.clone();
                if actual_value.unproven_item() {
                    resulting_type.set_unproven_item(false);
                    resulting_type.set_possibly_undefined(true, None);
                }

                if *actual_possibly_undefined {
                    resulting_type.set_possibly_undefined(true, None);

                    if !block_context.flags.inside_isset()
                        && !block_context.flags.inside_unset()
                        && !in_assignment
                        && let Some(span) = span
                    {
                        // oh no!
                        context.collector.report_with_code(
                            IssueCode::PossiblyUndefinedIntArrayIndex,
                            Issue::warning(format!(
                                "Possibly undefined array key `{}` accessed on `{}`.",
                                val,
                                list.get_id()
                            ))
                            .with_annotation(
                                Annotation::primary(span)
                                    .with_message(format!("Key `{val}` might not exist."))
                            )
                            .with_note(
                                "The analysis indicates this specific integer key might not be set when this access occurs."
                            )
                            .with_help(
                                format!(
                                    "Ensure the key `{val}` is always set before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing keys."
                                )
                            ),
                        );

                        resulting_type = resulting_type.as_nullable();
                    }
                }

                return resulting_type;
            }

            if in_assignment && block_context.flags.inside_reference() && type_param.is_never() {
                return get_null();
            }

            if !in_assignment {
                if type_param.is_never()
                    && let Some(span) = span
                {
                    let key = ArrayKey::Integer(val);
                    let may_exist = array_like_type.types.iter().any(|atomic| may_hold_key(atomic, &key));
                    if block_context.flags.inside_isset() {
                        if !may_exist {
                            report_impossible_isset(context, span, &key, list.get_id());
                        }

                        return get_undefined_null();
                    }

                    if may_exist {
                        *key_in_other_variant = true;

                        return get_null();
                    }

                    context.collector.report_with_code(
                        IssueCode::UndefinedIntArrayIndex,
                        Issue::error(format!(
                            "Undefined list index `{}` accessed on `{}`.",
                            val,
                            list.get_id()
                        ))
                        .with_annotation(
                            Annotation::primary(span)
                                .with_message(format!("Key `{val}` does not exist."))
                        )
                        .with_note(
                            "The analysis determined that this integer index is outside the defined bounds or known keys of the list."
                        )
                        .with_help(
                            format!(
                                "Ensure the index `{val}` exists before accessing it, or adjust the list access logic."
                            )
                        ),
                    );

                    return get_null();
                }

                let mut resulting_type = type_param.into_owned();
                resulting_type.set_possibly_undefined(true, None);

                return resulting_type;
            }
        }

        // A union of literal indexes reads only the elements it names.
        let literal_indexes: Option<Vec<i64>> = dim_type
            .types
            .iter()
            .map(|atomic| match atomic {
                TAtomic::Scalar(scalar) => scalar.get_literal_int_value(),
                _ => None,
            })
            .collect();

        if !in_assignment && let Some(literal_indexes) = literal_indexes.filter(|indexes| indexes.len() > 1) {
            let mut resulting_type: Option<TUnion> = None;
            let mut possibly_missing = false;
            for index in literal_indexes {
                let (optional, value) = match usize::try_from(index).ok().and_then(|index| known_elements.get(&index)) {
                    Some((optional, value)) => (*optional, value),
                    None if !element_type.is_never() => (true, element_type.as_ref()),
                    None => {
                        possibly_missing = true;
                        continue;
                    }
                };

                possibly_missing |= optional;
                resulting_type =
                    Some(add_optional_union_type(value.clone(), resulting_type.as_ref(), context.codebase));
            }

            if let Some(mut resulting_type) = resulting_type {
                *has_valid_expected_index = true;

                if possibly_missing {
                    if !block_context.flags.inside_isset()
                        && !block_context.flags.inside_unset()
                        && let Some(span) = span
                    {
                        context.collector.report_with_code(
                            IssueCode::PossiblyUndefinedIntArrayIndex,
                            Issue::warning(format!(
                                "Possibly undefined array key `{}` accessed on `{}`.",
                                dim_type.get_id(),
                                list.get_id()
                            ))
                            .with_annotation(Annotation::primary(span).with_message("Some of these keys might not exist."))
                            .with_help("Ensure the keys are set before accessing them, or use `isset()` or the null coalesce operator (`??`) to handle missing keys."),
                        );

                        resulting_type = resulting_type.as_nullable();
                    } else {
                        resulting_type.set_possibly_undefined(true, None);
                    }
                }

                return resulting_type;
            }
        }

        if !in_assignment
            && type_param.is_never()
            && !block_context.flags.inside_isset()
            && !block_context.flags.inside_unset()
            && !dim_type.types.is_empty()
            && dim_type.types.iter().all(|atomic| {
                matches!(atomic, TAtomic::Scalar(TScalar::Integer(integer)) if known_elements
                    .keys()
                    .all(|index| i64::try_from(*index).is_ok_and(|index| !integer.overlaps(TInteger::literal(index)))))
            })
        {
            if let Some(span) = span {
                context.collector.report_with_code(
                    IssueCode::UndefinedIntArrayIndex,
                    Issue::error(format!("No index of type `{}` exists on `{}`.", dim_type.get_id(), list.get_id()))
                        .with_annotation(Annotation::primary(span).with_message("None of these keys exist."))
                        .with_help("Ensure the index exists before accessing it, or adjust the list access logic."),
                );
            }

            return get_null();
        }

        for (_, known_item) in known_elements.values() {
            type_param = Cow::Owned(add_union_type(
                type_param.into_owned(),
                known_item,
                context.codebase,
                CombinerOptions::default(),
            ));
        }

        let mut result = if type_param.is_never() { get_mixed() } else { type_param.into_owned() };
        if !in_assignment {
            if context.settings.strict_array_index_existence
                && *has_valid_expected_index
                && !block_context.flags.inside_isset()
                && !block_context.flags.inside_unset()
                && let Some(span) = span
            {
                let key_label = dim_type
                    .get_single_literal_int_value()
                    .map(|v| format!("`{v}`"))
                    .unwrap_or_else(|| "the requested index".to_string());
                context.collector.report_with_code(
                    IssueCode::PossiblyUndefinedIntArrayIndex,
                    Issue::warning(format!("Possibly undefined array index accessed on `{}`.", list.get_id()))
                        .with_annotation(
                            Annotation::primary(span).with_message(format!("{key_label} might not exist.")),
                        )
                        .with_note(
                            "The list is not guaranteed to contain this index, so the access may produce `null` at runtime.",
                        )
                        .with_help(
                            "Ensure the index is always present before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing indices.",
                        ),
                );
                result = result.as_nullable();
            } else {
                result.set_possibly_undefined(true, None);
            }
        }

        return result;
    } else if let TAtomic::Array(TArray::List(TList { element_type, non_empty, .. })) = list {
        return if element_type.is_never() {
            if !in_assignment
                && !block_context.flags.inside_isset()
                && !block_context.flags.inside_unset()
                && let Some(span) = span
            {
                context.collector.report_with_code(
                    IssueCode::ImpossibleArrayAccess,
                    Issue::error(format!("Cannot access elements of an empty list `{}`.", list.get_id()))
                        .with_annotation(
                            Annotation::primary(span).with_message("The list is empty, no elements to access."),
                        )
                        .with_note(
                            "Attempting to access an element in an empty list will always result in a `null` value.",
                        )
                        .with_help("Ensure the list is not empty before accessing its elements."),
                );
            }

            get_null()
        } else {
            let mut elem_type = TUnion::clone(element_type);

            let is_definitely_defined = *non_empty && dim_type.get_single_literal_int_value() == Some(0);
            if !is_definitely_defined {
                if context.settings.strict_array_index_existence
                    && *has_valid_expected_index
                    && !in_assignment
                    && !block_context.flags.inside_isset()
                    && !block_context.flags.inside_unset()
                    && let Some(span) = span
                {
                    let key_label = dim_type
                        .get_single_literal_int_value()
                        .map(|v| format!("`{v}`"))
                        .unwrap_or_else(|| "the requested index".to_string());
                    context.collector.report_with_code(
                        IssueCode::PossiblyUndefinedIntArrayIndex,
                        Issue::warning(format!(
                            "Possibly undefined array index accessed on `{}`.",
                            list.get_id()
                        ))
                        .with_annotation(
                            Annotation::primary(span)
                                .with_message(format!("{key_label} might not exist.")),
                        )
                        .with_note(
                            "The list is not guaranteed to contain this index, so the access may produce `null` at runtime.",
                        )
                        .with_help(
                            "Ensure the index is always present before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing indices.",
                        ),
                    );

                    // PHP turns missing list indices into `null` at runtime; surface that
                    // explicitly so `=== null`, `??`, and `??=` checks behave correctly.
                    elem_type = elem_type.as_nullable();
                } else {
                    elem_type.set_possibly_undefined(true, None);
                }
            }

            elem_type
        };
    }
    // not a list shape; fall through to the mixed default

    get_mixed()
}

pub(crate) fn handle_array_access_on_keyed_array<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    span: Span,
    keyed_array: &TAtomic,
    index_type: &TUnion,
    in_assignment: bool,
    has_valid_expected_index: &mut bool,
    has_possibly_undefined: &mut bool,
    lacks_item: &mut bool,
    expected_index_types: &mut Vec<TUnion>,
    array_like_type: &TUnion,
    key_in_other_variant: &mut bool,
    reported_undefined_key: &mut bool,
    preserve_array_shapes: bool,
) -> TUnion
where
    A: Arena,
{
    let TAtomic::Array(TArray::Keyed(keyed_array)) = keyed_array else {
        return get_never();
    };
    let keyed_array = keyed_array.specialize(Some(index_type), context.codebase);

    let has_value_parameter = keyed_array.get_generic_parameters().is_some();
    if let Some(known_items) = keyed_array.get_known_items()
        && let Some(array_key) = index_type.get_single_array_key()
        && let Some((actual_possibly_undefined, actual_value)) = known_items.get(&array_key).cloned()
    {
        *has_valid_expected_index = true;

        let only_possible_key = keyed_array.non_empty
            && keyed_array.parameters.is_none()
            && known_items.iter().all(|(key, (_, value))| *key == array_key || value.is_never());
        let mut expression_type = actual_value;
        if actual_possibly_undefined && !only_possible_key {
            *has_possibly_undefined = true;
            expression_type.set_possibly_undefined(true, None);
            let suppress_for_generic = context.settings.allow_possibly_undefined_array_keys && has_value_parameter;
            if !in_assignment
                && !block_context.flags.inside_isset()
                && !block_context.flags.inside_unset()
                && !suppress_for_generic
            {
                context.collector.report_with_code(
                    match &array_key {
                        ArrayKey::Integer(_) => IssueCode::PossiblyUndefinedIntArrayIndex,
                        _ => IssueCode::PossiblyUndefinedStringArrayIndex,
                    },
                    Issue::warning(format!(
                        "Possibly undefined array key {} accessed on `{}`.",
                        array_key,
                        keyed_array.get_id()
                    ))
                    .with_annotation(
                        Annotation::primary(span).with_message(format!("Key {array_key} might not exist.")),
                    )
                    .with_note("The analysis indicates this specific key might not be set when this access occurs.")
                    .with_help(format!(
                        "Ensure the key {array_key} is always set before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing keys."
                    )),
                );

                expression_type = expression_type.as_nullable();
            }
        } else if array_like_type.types.len() > 1 {
            let sibling_list_may_lack_key = array_like_type.types.iter().any(|atomic_type| {
                if let TAtomic::Array(TArray::List(other_list)) = atomic_type
                    && let ArrayKey::Integer(k) = &array_key
                    && *k >= 0
                {
                    let idx = *k as usize;
                    let known_has_required = other_list
                        .known_elements
                        .as_ref()
                        .and_then(|elems| elems.get(&idx))
                        .is_some_and(|(optional, _)| !*optional);
                    let is_index_zero_on_non_empty = idx == 0 && other_list.non_empty;

                    !(known_has_required || is_index_zero_on_non_empty)
                } else {
                    false
                }
            });

            if sibling_list_may_lack_key {
                *has_possibly_undefined = true;
                *key_in_other_variant = true;
                expression_type.set_possibly_undefined(true, None);
            }
        }

        *has_possibly_undefined |= expression_type.unproven_item();
        expression_type.set_unproven_item(false);

        return expression_type;
    }

    let key_parameter = if in_assignment || block_context.flags.inside_isset() {
        Cow::Owned(get_arraykey())
    } else {
        let mut key_union = None;
        if let Some(known_items) = keyed_array.get_known_items()
            && !known_items.is_empty()
        {
            for array_key in known_items.keys() {
                key_union = Some(add_optional_union_type(array_key.to_union(), key_union.as_ref(), context.codebase));
            }
        }

        if let Some(parameters) = keyed_array.get_generic_parameters() {
            key_union = Some(add_optional_union_type(parameters.0.clone(), key_union.as_ref(), context.codebase));
        }

        if block_context.flags.inside_unset()
            && key_union.as_ref().is_some_and(|key| {
                key.types.iter().any(|atomic| {
                    matches!(atomic, TAtomic::Scalar(TScalar::String(string))
                        if !string.is_known_literal() && *string != TString::non_decimal_int())
                })
            })
        {
            key_union = Some(add_optional_union_type(get_int(), key_union.as_ref(), context.codebase));
        }

        Cow::Owned(key_union.unwrap_or(get_never()))
    };

    let mut value_parameter = if let Some(parameters) = keyed_array.get_generic_parameters() {
        Cow::Borrowed(parameters.1)
    } else {
        Cow::Owned(get_never())
    };

    let string_index_type = index_type;
    let index_type = &*with_integer_string_keys(index_type);

    let index_type_contained_by_expected = [index_type, string_index_type].into_iter().any(|index_type| {
        is_contained_by(context.codebase, index_type, &key_parameter, true, false, false, &mut ComparisonResult::new())
    });

    // Also accept when the expected key type is contained by the provided index type, i.e., the
    // index is a wider superset of the possible keys (e.g., `array<1, T>` indexed by `int`).
    // Such an access is not a type error; it may simply fail to find the key at runtime, which
    // is a separate concern (handled via the known-items / undefined-key path below).
    // Skip the lenient branch when the expected key type is `never` (empty array): `never` is
    // trivially contained by anything, so allowing it would silently accept indexing an empty
    // array like `[]` with any key.
    let expected_contained_by_index = !index_type_contained_by_expected
        && !key_parameter.is_never()
        && !can_throw_as_offset(index_type)
        && (key_parameter.has_int() && index_type.types.iter().any(may_be_integer_string)
            || is_key_type_reachable_by_index(context, &key_parameter, &without_late_static_class_strings(index_type)));

    if index_type_contained_by_expected || expected_contained_by_index {
        *has_valid_expected_index = true;
    } else {
        expected_index_types.push(key_parameter.clone().into_owned());
    }

    if let Some(known_items) = keyed_array.get_known_items() {
        if let Some(array_key) = index_type.get_single_array_key() {
            if in_assignment && !has_value_parameter {
                // In an assignment to a non-existent key, the value before assignment is effectively null.
                // This allows upstream logic to promote it to an array.
                return get_null();
            }

            // This is a read access to a non-existent key.
            if context.settings.allow_possibly_undefined_array_keys && has_value_parameter {
                *has_possibly_undefined = true;

                return value_parameter.into_owned();
            }

            let result = if in_assignment && has_value_parameter && !value_parameter.is_mixed() {
                if block_context.flags.inside_reference() {
                    *has_possibly_undefined = true;
                }

                // Assignment to a new key on an array with explicit generic parameters - allow it without error
                // This handles cases like $_SERVER (which has ...<non-empty-string, string>)
                // But NOT unsealed arrays with just `...` (which have mixed as value type)
                value_parameter.into_owned()
            } else if !block_context.flags.inside_isset() {
                let key_may_exist_in_generic_params = has_value_parameter;
                // Check if we're in a union type and if ANY other member has this key
                let key_exists_in_other_variant = key_may_exist_in_generic_params
                    || array_like_type.types.iter().any(|atomic| may_hold_key(atomic, &array_key));

                if key_exists_in_other_variant {
                    *has_possibly_undefined = true;
                    if !key_may_exist_in_generic_params
                        || context.settings.strict_array_index_existence
                        || !context.settings.allow_possibly_undefined_array_keys
                    {
                        *key_in_other_variant = true;
                    }
                } else {
                    // Key doesn't exist in any variant - report error (only once for union types)
                    if !in_assignment && !*reported_undefined_key {
                        *reported_undefined_key = true;

                        let (issue_code, key_kind) = match &array_key {
                            ArrayKey::Integer(_) => (IssueCode::UndefinedIntArrayIndex, "integer"),
                            _ => (IssueCode::UndefinedStringArrayIndex, "string"),
                        };

                        context.collector.report_with_code(
                            issue_code,
                            Issue::error(format!(
                                "Undefined array key {} accessed on `{}`.",
                                array_key,
                                keyed_array.get_id()
                            ))
                            .with_annotation(
                                Annotation::primary(span)
                                    .with_message(format!("Key {array_key} does not exist."))
                            )
                            .with_note(if block_context.flags.inside_unset() {
                                "Unsetting a key that does not exist has no effect.".to_string()
                            } else {
                                format!(
                                    "Attempting to access a non-existent {key_kind} key will raise a warning/notice at runtime."
                                )
                            })
                            .with_help(
                                format!(
                                    "Ensure the key {array_key} exists before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing keys."
                                )
                            ),
                        );
                    }
                }

                if has_value_parameter { value_parameter.into_owned() } else { get_null() }
            } else if has_value_parameter {
                // Inside isset() check on array with generic parameters - the key might exist at runtime
                // Don't report impossible isset - just return the value type as possibly undefined
                *has_possibly_undefined = true;

                if value_parameter.is_mixed() { get_mixed() } else { value_parameter.into_owned() }
            } else {
                // Inside isset() but array has NO generic parameters - key definitely doesn't exist
                // However, if we're processing a union type, check if ANY other member has this key
                // Only report error if NONE of the union members have the key (type narrowing is valid otherwise)
                if !array_like_type.types.iter().any(|atomic| may_hold_key(atomic, &array_key)) {
                    report_impossible_isset(context, span, &array_key, keyed_array.get_id());
                }

                get_undefined_null()
            };

            // since we're emitting a very specific error
            // we don't want to emit another error afterwards
            *has_valid_expected_index = true;

            return result;
        }

        let possible_keys: Vec<ArrayKey> = index_type.types.iter().filter_map(TAtomic::to_array_key).collect();

        let mut key_possibly_missing = false;
        let all_keys_known = !possible_keys.is_empty() && possible_keys.len() == index_type.types.len();
        if all_keys_known {
            for key in &possible_keys {
                if let Some((optional, known_item)) = known_items.get(key) {
                    key_possibly_missing |= *optional;
                    value_parameter = Cow::Owned(add_array_access_union_type(
                        value_parameter.into_owned(),
                        known_item,
                        context.codebase,
                        preserve_array_shapes,
                    ));
                } else {
                    key_possibly_missing =
                        !value_parameter.is_never() || possible_keys.iter().any(|key| known_items.contains_key(key));
                }
            }
        } else {
            let may_be_any_key = |atomic: &TAtomic| {
                atomic.is_array_key()
                    || atomic.is_mixed()
                    || atomic.is_generic_parameter()
                    || matches!(atomic, TAtomic::Scalar(TScalar::Generic | TScalar::Numeric))
            };
            let index_may_be_int = index_type.types.iter().any(|atomic| {
                may_be_any_key(atomic)
                    || atomic.is_int()
                    || matches!(atomic, TAtomic::Scalar(TScalar::Bool(_)) | TAtomic::Resource(_))
            });
            let index_may_be_string = index_type
                .types
                .iter()
                .any(|atomic| may_be_any_key(atomic) || atomic.is_any_string() || atomic.is_null());

            // An int offset never reads a string key: PHP stores a numeric string key as an int.
            if let Some((fallback_key, _)) = keyed_array.get_generic_parameters() {
                let fallback_may_be = |is_kind: fn(&TAtomic) -> bool| {
                    fallback_key.types.iter().any(|atomic| {
                        is_kind(atomic) || atomic.is_array_key() || atomic.is_mixed() || atomic.is_generic_parameter()
                    })
                };

                let fallback_may_be_int = fallback_may_be(TAtomic::is_int);
                if !(index_may_be_int && fallback_may_be_int)
                    && !(index_may_be_string && (fallback_may_be_int || fallback_may_be(TAtomic::is_any_string)))
                {
                    value_parameter = Cow::Owned(get_never());
                }
            }

            for (key, (_, known_item)) in known_items.iter() {
                let key_is_reachable = match key {
                    ArrayKey::Integer(_) => index_may_be_int || index_may_be_string,
                    ArrayKey::String(_) => index_may_be_string,
                    ArrayKey::ClassLikeConstant { .. } => true,
                };

                if !key_is_reachable {
                    continue;
                }

                value_parameter = Cow::Owned(add_array_access_union_type(
                    value_parameter.into_owned(),
                    known_item,
                    context.codebase,
                    preserve_array_shapes,
                ));
            }
        }

        if value_parameter.is_never()
            && !in_assignment
            && !can_throw_as_offset(index_type)
            && !known_items.values().any(|(_, known_item)| known_item.is_never())
        {
            *has_possibly_undefined = true;
            *lacks_item = true;

            return get_never();
        }

        let array_key = get_arraykey();
        let is_contained = is_contained_by(
            context.codebase,
            &key_parameter,
            if index_type.is_mixed() { &array_key } else { index_type },
            true,
            value_parameter.ignore_falsable_issues(),
            false,
            &mut ComparisonResult::new(),
        );

        if is_contained {
            *has_valid_expected_index = true;
        }

        if key_possibly_missing || !all_keys_known {
            *has_possibly_undefined = true;
        }

        if ((context.settings.strict_array_index_existence && (key_possibly_missing || !all_keys_known))
            || (key_possibly_missing
                && (!has_value_parameter
                    || (!context.settings.allow_possibly_undefined_array_keys
                        && index_type.get_single_array_key().is_some()))))
            && !in_assignment
            && !block_context.flags.inside_isset()
            && !block_context.flags.inside_unset()
        {
            let index_type_str = index_type.get_id();
            let code = match index_type.get_single_array_key() {
                Some(ArrayKey::Integer(_)) => IssueCode::PossiblyUndefinedIntArrayIndex,
                Some(ArrayKey::String(_)) => IssueCode::PossiblyUndefinedStringArrayIndex,
                Some(ArrayKey::ClassLikeConstant { .. }) => IssueCode::PossiblyUndefinedArrayIndex,
                None => non_literal_index_code(index_type),
            };

            context.collector.report_with_code(
                code,
                Issue::warning(format!(
                    "Possibly undefined array key `{index_type_str}` accessed on `{}`.",
                    keyed_array.get_id()
                ))
                .with_annotation(
                    Annotation::primary(span)
                        .with_message(format!("Key `{index_type_str}` might not exist.")),
                )
                .with_note(
                    "The analysis indicates this specific key might not be set when this access occurs.",
                )
                .with_help(format!(
                    "Ensure the key {index_type_str} is always set before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing keys."
                )),
            );

            return value_parameter.into_owned().as_nullable();
        }

        value_parameter.into_owned()
    } else {
        // TODO Handle Assignments
        // if (block_context.flags.inside_assignment() && replacement_type) {

        // }
        if has_value_parameter {
            let key_is_definitely_defined =
                keyed_array.non_empty && key_parameter.get_single_array_key().is_some() && {
                    let array_key = get_arraykey();

                    is_contained_by(
                        context.codebase,
                        &key_parameter,
                        if index_type.is_mixed() { &array_key } else { index_type },
                        false,
                        false,
                        false,
                        &mut ComparisonResult::new(),
                    )
                };

            if (!in_assignment || block_context.flags.inside_reference()) && !key_is_definitely_defined {
                *has_possibly_undefined = true;

                let inside_isset_or_unset = block_context.flags.inside_isset() || block_context.flags.inside_unset();
                let lax_warn = !context.settings.allow_possibly_undefined_array_keys;
                let strict = context.settings.strict_array_index_existence;

                if !in_assignment && !inside_isset_or_unset && (lax_warn || strict) {
                    let single_key = index_type.get_single_array_key();
                    if strict || single_key.is_some() {
                        let index_type_str = index_type.get_id();
                        let code = match &single_key {
                            Some(ArrayKey::Integer(_)) => IssueCode::PossiblyUndefinedIntArrayIndex,
                            Some(ArrayKey::String(_)) => IssueCode::PossiblyUndefinedStringArrayIndex,
                            Some(ArrayKey::ClassLikeConstant { .. }) => IssueCode::PossiblyUndefinedArrayIndex,
                            None => non_literal_index_code(index_type),
                        };

                        context.collector.report_with_code(
                            code,
                            Issue::warning(format!(
                                "Possibly undefined array key `{index_type_str}` accessed on `{}`.",
                                keyed_array.get_id()
                            ))
                            .with_annotation(
                                Annotation::primary(span)
                                    .with_message(format!("Key `{index_type_str}` might not exist."))
                            )
                            .with_note(
                                "The analysis indicates this specific key might not be set when this access occurs."
                            )
                            .with_help(
                                format!(
                                    "Ensure the key {index_type_str} is always set before accessing it, or use `isset()` or the null coalesce operator (`??`) to handle potential missing keys."
                                )
                            ),
                        );
                    }
                }

                if strict && !inside_isset_or_unset {
                    return value_parameter.into_owned().as_nullable();
                }
            }

            value_parameter.into_owned()
        } else if in_assignment && !block_context.flags.inside_reference() {
            get_never()
        } else {
            get_null()
        }
    }
}

pub(crate) fn get_primary_array_access_parameters<A>(
    context: &Context<'_, '_, A>,
    atomic: &TAtomic,
    for_assignment: bool,
) -> Option<(TUnion, TUnion)>
where
    A: Arena,
{
    let TAtomic::Object(TObject::Named(named_object)) = atomic else {
        return None;
    };

    let array_access = word(b"ArrayAccess");
    if !context.codebase.is_instance_of(named_object.name.as_bytes(), array_access.as_bytes()) {
        return None;
    }

    let metadata = context.codebase.get_class_like(named_object.name.as_bytes())?;
    let array_access_metadata = context.codebase.get_class_like(array_access.as_bytes())?;
    let key_template = array_access_metadata.template_types.first().map(|(name, _)| *name)?;
    let value_template = array_access_metadata.template_types.get_index(1).map(|(name, _)| *name)?;
    let key = get_specialized_template_type(
        context.codebase,
        key_template,
        array_access,
        metadata,
        named_object.get_type_parameters(),
    )
    .unwrap_or_else(get_mixed);

    let value = get_array_access_method_value_type(context, metadata, named_object, for_assignment)
        .filter(|value| for_assignment || !value.is_mixed())
        .unwrap_or_else(|| {
            get_specialized_template_type(
                context.codebase,
                value_template,
                array_access,
                metadata,
                named_object.get_type_parameters(),
            )
            .unwrap_or_else(get_mixed)
        });

    Some((key, value))
}

pub(crate) fn handle_array_access_on_named_object<A>(
    context: &mut Context<'_, '_, A>,
    span: Span,
    named_object: &TAtomic,
    index_type: &TUnion,
    has_valid_expected_index: &mut bool,
    expected_index_types: &mut Vec<TUnion>,
    assign_value_type: Option<&TUnion>,
) -> TUnion
where
    A: Arena,
{
    fn visit_array_access_parameters<A>(
        context: &Context<'_, '_, A>,
        atomic: &TAtomic,
        for_assignment: bool,
        visitor: &mut impl FnMut(TUnion, TUnion),
    ) where
        A: Arena,
    {
        if let Some((key, value)) = get_primary_array_access_parameters(context, atomic, for_assignment) {
            visitor(key, value);
        }

        for intersection in atomic.get_intersection_types().unwrap_or_default() {
            visit_array_access_parameters(context, intersection, for_assignment, visitor);
        }
    }

    let parameters = if !named_object.has_intersection_types() {
        get_primary_array_access_parameters(context, named_object, assign_value_type.is_some())
    } else {
        let mut keys = None;
        let mut fallback = None;
        let mut read_type = None;
        visit_array_access_parameters(context, named_object, assign_value_type.is_some(), &mut |key, value| {
            if assign_value_type.is_none()
                && is_contained_by(
                    context.codebase,
                    index_type,
                    &key,
                    false,
                    false,
                    false,
                    &mut ComparisonResult::new(),
                )
            {
                read_type = Some(match read_type.take() {
                    Some(previous) => intersect_read_types(&previous, &value, context.codebase),
                    None => value,
                });
                fallback = None;
            } else if read_type.is_none() {
                fallback = Some(add_optional_union_type(value, fallback.as_ref(), context.codebase));
            }

            keys = Some(add_optional_union_type(key, keys.as_ref(), context.codebase));
        });

        keys.map(|key| (key, read_type.or(fallback).unwrap_or_else(get_mixed)))
    };

    // TODO: we should analyze calls to `offsetSet` and `offsetGet` here.
    let Some((expected_key_type, mut resulting_value_type)) = parameters else {
        context.collector.report_with_code(
            IssueCode::InvalidArrayAccess,
            Issue::error(format!(
                "Cannot access array index on object `{}` that does not implement `ArrayAccess`.",
                named_object.get_id()
            ))
            .with_annotation(Annotation::primary(span).with_message("Object does not implement `ArrayAccess`."))
            .with_note("Only objects implementing `ArrayAccess` can be accessed like arrays.")
            .with_help("Ensure the object implements `ArrayAccess` before attempting to access it as an array."),
        );

        *has_valid_expected_index = true;

        return get_never();
    };

    let mut union_comparison_result = ComparisonResult::new();
    let index_type_contained_by_expected = is_contained_by(
        context.codebase,
        index_type,
        &expected_key_type,
        false,
        false,
        false,
        &mut union_comparison_result,
    );

    if index_type_contained_by_expected {
        *has_valid_expected_index = true;
    } else {
        expected_index_types.push(expected_key_type);
    }

    // Validate the assigned value type against the expected value type
    if let Some(assign_value_type) = assign_value_type
        && !resulting_value_type.is_mixed()
    {
        let mut value_comparison_result = ComparisonResult::new();
        let value_type_contained = is_contained_by(
            context.codebase,
            assign_value_type,
            &resulting_value_type,
            true,
            assign_value_type.ignore_falsable_issues(),
            false,
            &mut value_comparison_result,
        );

        if !value_type_contained {
            let expected_type_str = resulting_value_type.get_id();
            let assigned_type_str = assign_value_type.get_id();

            context.collector.report_with_code(
                IssueCode::InvalidArrayAccessAssignmentValue,
                Issue::error(format!(
                    "Invalid value type for `ArrayAccess` assignment: expected `{expected_type_str}`, got `{assigned_type_str}`."
                ))
                .with_annotation(
                    Annotation::primary(span).with_message(format!("Expected value of type `{expected_type_str}`"))
                )
                .with_note(format!(
                    "The `ArrayAccess` implementation expects values of type `{expected_type_str}`, but `{assigned_type_str}` was provided."
                ))
                .with_help("Ensure the assigned value matches the `offsetSet()` value parameter."),
            );
        }
    }

    resulting_value_type.set_possibly_undefined(true, None);
    resulting_value_type
}

/// The value type `offsetSet()` takes (for a write) or `offsetGet()` returns (for a read).
fn get_array_access_method_value_type<A>(
    context: &Context<'_, '_, A>,
    class_metadata: &ClassLikeMetadata,
    named_object: &TNamedObject,
    for_assignment: bool,
) -> Option<TUnion>
where
    A: Arena,
{
    let method_name = word(if for_assignment { b"offsetSet".as_slice() } else { b"offsetGet" });
    let method_id =
        context.codebase.get_declaring_method_identifier(&MethodIdentifier::new(named_object.name, method_name));
    let method = context.codebase.get_method_by_id(&method_id)?;
    let mut value_type = if for_assignment {
        method
            .parameters
            .get(1)?
            .get_type_metadata()
            .map(|metadata| metadata.type_union.clone())
            .unwrap_or_else(get_mixed)
    } else {
        method.return_type_metadata.as_ref()?.type_union.clone()
    };

    if value_type.has_template_types() {
        let mut template_result = TemplateResult::default();
        for node in value_type.get_all_child_nodes() {
            if let TypeRef::Atomic(TAtomic::GenericParameter(parameter)) = node
                && let GenericParent::ClassLike(class_name) = parameter.defining_entity
                && let Some(template_type) = get_specialized_template_type(
                    context.codebase,
                    parameter.parameter_name,
                    class_name,
                    class_metadata,
                    named_object.get_type_parameters(),
                )
            {
                template_result.add_lower_bound(parameter.parameter_name, parameter.defining_entity, template_type);
            }
        }

        value_type = inferred_type_replacer::replace(&value_type, &template_result, context.codebase);
    }

    expand_union(
        context.codebase,
        &mut value_type,
        &TypeExpansionOptions {
            self_class: Some(method_id.get_class_name()),
            static_class_type: StaticClassType::Object(TObject::Named(named_object.clone())),
            function_is_final: class_metadata.flags.is_final(),
            ..Default::default()
        },
    );

    Some(value_type)
}

pub(crate) fn get_string_offset(value: &[u8]) -> Option<i64> {
    std::str::from_utf8(value.trim_ascii()).ok()?.parse().ok()
}

fn string_offsets_as_ints(index_type: &TUnion) -> Option<TUnion> {
    let mut atomics = Vec::with_capacity(index_type.types.len());
    for atomic in index_type.types.iter() {
        match atomic {
            TAtomic::Scalar(TScalar::Integer(_)) => atomics.push(atomic.clone()),
            TAtomic::Scalar(TScalar::String(string)) => {
                atomics.push(TAtomic::Scalar(match string.get_known_literal_value() {
                    Some(value) => TScalar::literal_int(get_string_offset(value)?),
                    None if string.is_decimal_int == Some(true) => TScalar::int(),
                    None => return None,
                }));
            }
            TAtomic::GenericParameter(parameter) => {
                atomics.extend(string_offsets_as_ints(&parameter.constraint)?.types.into_owned());
            }
            _ => return None,
        }
    }

    Some(index_type.clone_with_types(atomics))
}

pub(crate) fn handle_array_access_on_string<A>(
    context: &Context<'_, '_, A>,
    string: TAtomic,
    index_type: &TUnion,
    in_assignment: bool,
    has_valid_expected_index: &mut bool,
    expected_index_types: &mut Vec<TUnion>,
) -> TUnion
where
    A: Arena,
{
    let mut non_empty = false;
    let mut is_literal = false;
    let as_ints = if index_type.types.iter().all(TAtomic::is_int) { None } else { string_offsets_as_ints(index_type) };
    let index_type = as_ints.as_ref().unwrap_or(index_type);

    let valid_index_type = if let TAtomic::Scalar(TScalar::String(scalar_string)) = string {
        non_empty = scalar_string.is_non_empty();

        if let Some(TStringLiteral::Value(val)) = scalar_string.literal {
            is_literal = true;

            // A write past the end pads the string with spaces.
            if in_assignment {
                TUnion::from_atomic(TAtomic::Scalar(TScalar::Integer(TInteger::From(-(val.len() as i64)))))
            } else if val.is_empty() {
                get_never()
            } else {
                TUnion::from_atomic(TAtomic::Scalar(TScalar::Integer(TInteger::Range(
                    -(val.len() as i64),
                    val.len() as i64 - 1,
                ))))
            }
        } else {
            get_int()
        }
    } else {
        get_int()
    };

    let index_is_valid = is_contained_by(
        context.codebase,
        index_type,
        &valid_index_type,
        false,
        false,
        false,
        &mut ComparisonResult::new(),
    );

    if index_is_valid
        || (is_literal
            && can_expression_types_be_identical(context.codebase, index_type, &valid_index_type, false, false))
    {
        *has_valid_expected_index = true;
    } else {
        expected_index_types.push(valid_index_type);
    }

    let definitely_set = non_empty
        && if is_literal { index_is_valid } else { matches!(index_type.get_single_literal_int_value(), Some(0 | -1)) };

    let mut result = if non_empty { get_non_empty_string() } else { get_string() };
    if !definitely_set {
        result.set_possibly_undefined(true, None);
    }

    result
}

pub(crate) fn handle_array_access_on_mixed<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    span: Span,
    mixed: &TAtomic,
) -> TUnion
where
    A: Arena,
{
    if !block_context.flags.inside_isset() {
        if block_context.flags.inside_assignment() {
            if matches!(mixed, TAtomic::Never) {
                context.collector.report_with_code(
                    IssueCode::ImpossibleArrayAssignment,
                    Issue::error(
                        "Cannot perform array assignment on type `never`."
                    )
                    .with_annotation(
                        Annotation::primary(span)
                            .with_message("Base expression has type `never`.")
                    )
                    .with_note(
                        "An expression with type `never` cannot produce a value to assign to."
                    )
                    .with_help(
                        "This code path is unreachable because the base expression will never complete normally (e.g., it throws, exits, or loops forever). Remove the assignment."
                    ),
                );
            } else if !mixed.is_mixed_isset_from_loop() {
                context.collector.report_with_code(
                    IssueCode::MixedArrayAssignment,
                    Issue::error(format!(
                        "Unsafe array assignment on type `{}`.",
                        mixed.get_id()
                    ))
                    .with_annotation(
                        Annotation::primary(span)
                            .with_message("Cannot safely assign to index because base type is `mixed`.")
                    )
                    .with_note(
                        "The variable being assigned to might not be an array at runtime."
                    )
                    .with_help(
                        "Ensure the variable holds an array before assigning to an index, potentially using type checks or assertions."
                    ),
                );
            }
        } else if !context.collector.report_ignored(IssueCode::MixedArrayAccess.as_str(), span) {
            context.collector.report_with_code(
                IssueCode::MixedArrayAccess,
                Issue::error(format!("Unsafe array access on type `{}`.", mixed.get_id()))
                .with_annotation(Annotation::primary(span).with_message("Cannot safely access index because base type is `mixed`."))
                .with_note("The variable being accessed might not be an array at runtime.")
                .with_help("Ensure the variable holds an array before accessing an index, potentially using type checks or assertions."),
            );
        }
    }

    if matches!(mixed, TAtomic::Never) || mixed.is_mixed_isset_from_loop() {
        return get_mixed_maybe_from_loop(true);
    }

    get_mixed()
}

/// Whether `index` is a template that the array itself is keyed by (`$a[$k]` with `array<K, V> $a` and `K $k`):
/// such a key was produced as a key of that array, so it is one.
fn is_key_template_of(index: &TAtomic, array_like_type: &TUnion, codebase: &CodebaseMetadata) -> bool {
    let TAtomic::GenericParameter(parameter) = index else {
        return false;
    };

    array_like_type.types.iter().any(|atomic| {
        let TAtomic::Array(array) = atomic else {
            return false;
        };

        get_array_parameters(array, codebase).0.types.iter().any(|key| {
            matches!(key, TAtomic::GenericParameter(key)
                if key.parameter_name == parameter.parameter_name && key.defining_entity == parameter.defining_entity)
        })
    })
}

fn without_late_static_class_strings(index_type: &TUnion) -> Cow<'_, TUnion> {
    if !index_type.types.iter().any(|atomic| {
        matches!(
            atomic,
            TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. }))
                if matches!(constraint.as_ref(), TAtomic::Object(TObject::Named(named)) if named.is_static)
        )
    }) {
        return Cow::Borrowed(index_type);
    }

    let mut index_type = index_type.clone();
    for atomic in index_type.types.to_mut() {
        if let TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) = atomic
            && let TAtomic::Object(TObject::Named(named)) = Arc::make_mut(constraint)
        {
            named.is_static = false;
            named.is_this = false;
        }
    }

    Cow::Owned(index_type)
}

/// The possibly-undefined code for a key that is not one literal: by what the key can be at runtime.
fn non_literal_index_code(index_type: &TUnion) -> IssueCode {
    fn classify(union: &TUnion, int: &mut bool, string: &mut bool) {
        for atomic in union.types.iter() {
            match atomic {
                TAtomic::Scalar(TScalar::Integer(_) | TScalar::Float(_) | TScalar::Bool(_)) => *int = true,
                TAtomic::Scalar(TScalar::String(_) | TScalar::ClassLikeString(_)) | TAtomic::Null => *string = true,
                TAtomic::GenericParameter(parameter) => classify(&parameter.constraint, int, string),
                _ => {
                    *int = true;
                    *string = true;
                }
            }
        }
    }

    let (mut int, mut string) = (false, false);
    classify(index_type, &mut int, &mut string);
    match (int, string) {
        (true, false) => IssueCode::PossiblyUndefinedIntArrayIndex,
        (false, true) => IssueCode::PossiblyUndefinedStringArrayIndex,
        _ => IssueCode::PossiblyUndefinedArrayIndex,
    }
}
