use mago_allocator::Arena;
use mago_names::scope::NamespaceScope;
use mago_phpdoc_syntax::cst::r#type::Type;
use mago_span::HasSpan;
use mago_syntax::cst::Hint;
use mago_syntax::cst::Identifier;
use mago_syntax::cst::UnionHint;
use mago_word::Word;
use mago_word::word;

use crate::metadata::ttype::TypeMetadata;
use crate::scanner::Context;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::callable::TCallableSignature;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::builder;
use crate::ttype::error::TypeError;
use crate::ttype::get_bool;
use crate::ttype::get_false;
use crate::ttype::get_float;
use crate::ttype::get_int;
use crate::ttype::get_mixed;
use crate::ttype::get_mixed_callable;
use crate::ttype::get_mixed_iterable;
use crate::ttype::get_mixed_keyed_array;
use crate::ttype::get_never;
use crate::ttype::get_null;
use crate::ttype::get_nullable_float;
use crate::ttype::get_nullable_int;
use crate::ttype::get_nullable_object;
use crate::ttype::get_nullable_string;
use crate::ttype::get_object;
use crate::ttype::get_string;
use crate::ttype::get_true;
use crate::ttype::get_void;
use crate::ttype::resolution::TypeResolutionContext;
use crate::ttype::union::TUnion;
use crate::ttype::wrap_atomic;

#[inline]
pub fn get_type_metadata_from_hint<'arena, A>(
    hint: &'arena Hint<'arena>,
    classname: Option<Word>,
    context: &mut Context<'_, 'arena, A>,
) -> TypeMetadata
where
    A: Arena,
{
    let type_union = get_union_from_hint(hint, classname, context);

    let mut type_metadata = TypeMetadata::new(type_union, hint.span());
    type_metadata.from_docblock = false;
    type_metadata
}

#[inline]
pub fn get_type_metadata_from_type(
    ttype: &Type<'_>,
    classname: Option<Word>,
    type_context: &TypeResolutionContext,
    scope: &NamespaceScope,
) -> Result<TypeMetadata, TypeError> {
    builder::get_union_from_type(ttype, scope, type_context, classname).map(|type_union| {
        let mut type_metadata = TypeMetadata::new(type_union, ttype.span());
        type_metadata.from_docblock = true;
        type_metadata
    })
}

#[inline]
fn get_union_from_hint<'arena, A>(
    hint: &'arena Hint<'arena>,
    classname: Option<Word>,
    context: &mut Context<'_, 'arena, A>,
) -> TUnion
where
    A: Arena,
{
    match hint {
        Hint::Parenthesized(parenthesized_hint) => get_union_from_hint(parenthesized_hint.hint, classname, context),
        Hint::Identifier(identifier) => get_union_from_identifier_hint(identifier, context),
        Hint::Nullable(nullable_hint) => match nullable_hint.hint {
            Hint::Null(_) => get_null(),
            Hint::String(_) => get_nullable_string(),
            Hint::Integer(_) => get_nullable_int(),
            Hint::Float(_) => get_nullable_float(),
            Hint::Object(_) => get_nullable_object(),
            _ => get_union_from_hint(nullable_hint.hint, classname, context).as_nullable(),
        },
        Hint::Union(UnionHint { left: Hint::Null(_), right, .. }) => match right {
            Hint::Null(_) => get_null(),
            Hint::String(_) => get_nullable_string(),
            Hint::Integer(_) => get_nullable_int(),
            Hint::Float(_) => get_nullable_float(),
            Hint::Object(_) => get_nullable_object(),
            _ => get_union_from_hint(right, classname, context).as_nullable(),
        },
        Hint::Union(UnionHint { left, right: Hint::Null(_), .. }) => match left {
            Hint::Null(_) => get_null(),
            Hint::String(_) => get_nullable_string(),
            Hint::Integer(_) => get_nullable_int(),
            Hint::Float(_) => get_nullable_float(),
            Hint::Object(_) => get_nullable_object(),
            _ => get_union_from_hint(left, classname, context).as_nullable(),
        },
        Hint::Union(union_hint) => {
            let left = get_union_from_hint(union_hint.left, classname, context);
            let right = get_union_from_hint(union_hint.right, classname, context);

            let mut combined_types = Vec::with_capacity(left.types.len() + right.types.len());
            combined_types.extend(left.types.into_owned());
            combined_types.extend(right.types.into_owned());

            TUnion::from_vec(combined_types)
        }
        Hint::Null(_) => get_null(),
        Hint::True(_) => get_true(),
        Hint::False(_) => get_false(),
        Hint::Array(_) => get_mixed_keyed_array(),
        Hint::Callable(_) => get_mixed_callable(),
        Hint::Static(_) => {
            let classname = classname.unwrap_or_else(|| word("static"));

            wrap_atomic(TAtomic::Object(TObject::Named(TNamedObject::new_static(classname))))
        }
        Hint::Self_(_) => {
            let classname = classname.unwrap_or_else(|| word("static"));

            wrap_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(classname))))
        }
        Hint::Void(_) => get_void(),
        Hint::Never(_) => get_never(),
        Hint::Float(_) => get_float(),
        Hint::Bool(_) => get_bool(),
        Hint::Integer(_) => get_int(),
        Hint::String(_) => get_string(),
        Hint::Object(_) => get_object(),
        Hint::Mixed(_) => get_mixed(),
        Hint::Parent(_) => wrap_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(word("parent"))))),
        Hint::Intersection(intersection) => {
            let left = get_union_from_hint(intersection.left, classname, context);
            let right = get_union_from_hint(intersection.right, classname, context);

            let left_types = left.types;
            let right_types = right.types;
            let mut intersection_types = vec![];
            for left_type in left_types.into_owned() {
                if !left_type.can_be_intersected() {
                    // should be an error.
                    continue;
                }

                for right_type in right_types.as_ref() {
                    if !right_type.can_be_intersected() {
                        // should be an error.
                        continue;
                    }

                    let mut intersection = left_type.clone();
                    if let Some(nested_intersections) = right_type.get_intersection_types() {
                        let mut right_base = right_type.clone();
                        if let Some(intersections) = right_base.get_intersection_types_mut() {
                            intersections.clear();
                        }

                        intersection.add_intersection_type(right_base);
                        for nested in nested_intersections {
                            intersection.add_intersection_type(nested.clone());
                        }
                    } else {
                        intersection.add_intersection_type(right_type.clone());
                    }

                    intersection_types.push(intersection);
                }
            }

            if intersection_types.is_empty() { get_never() } else { TUnion::from_vec(intersection_types) }
        }
        Hint::Iterable(_) => get_mixed_iterable(),
    }
}

#[inline]
fn get_union_from_identifier_hint<'arena, A>(
    identifier: &'arena Identifier<'arena>,
    context: &Context<'_, 'arena, A>,
) -> TUnion
where
    A: Arena,
{
    let name = context.resolved_names.get(identifier);

    if name.eq_ignore_ascii_case(b"Generator") {
        let mixed_default = || {
            let mut union = get_mixed();
            union.set_from_template_default(true);
            union
        };

        return wrap_atomic(TAtomic::Object(TObject::Named(
            TNamedObject::new(word(name)).with_type_parameters(Some(vec![
                mixed_default(),
                mixed_default(),
                mixed_default(),
                mixed_default(),
            ])),
        )));
    }

    if name.eq_ignore_ascii_case(b"Closure") {
        return wrap_atomic(TAtomic::Callable(TCallable::Signature(TCallableSignature::mixed(true))));
    }

    wrap_atomic(TAtomic::Reference(TReference::Symbol {
        name: word(name),
        parameters: None,
        variances: None,
        intersection_types: None,
    }))
}

/// Merges a `@return` type with the declared return type: nullability is kept as for any docblock, and so is every
/// declared member the docblock says nothing about, so `@return iterable<object>` on `iterable|Output` still allows
/// an `Output`.
///
/// A declared member is described by the docblock when it contains one of the docblock's members; a docblock member
/// that no single declared member contains describes every declared member it may overlap, so `iterable<object>` on
/// `array|Traversable` describes both.
pub fn merge_return_type_with_native(docblock_type: TypeMetadata, real_type: Option<&TypeMetadata>) -> TypeMetadata {
    let merged = merge_type_preserving_nullability(docblock_type, real_type);
    let Some(real_type) = real_type else {
        return merged;
    };

    let native = real_type.type_union.types.as_ref();
    let documented = merged.type_union.types.as_ref();
    if native.len() < 2 || documented.iter().any(|atomic| kind_of(atomic).is_none()) {
        return merged;
    }

    let mut described = vec![false; native.len()];
    for documented_atomic in documented {
        let containing: Vec<usize> =
            (0..native.len()).filter(|index| native_contains(&native[*index], documented_atomic)).collect();

        if containing.is_empty() {
            for (index, native_atomic) in native.iter().enumerate() {
                described[index] |= native_overlaps(native_atomic, documented_atomic);
            }
        } else {
            for index in containing {
                described[index] = true;
            }
        }
    }

    let mut undescribed = native
        .iter()
        .zip(described)
        .filter(|(atomic, described)| !described && !atomic.is_null())
        .map(|(atomic, _)| atomic.clone())
        .peekable();

    if undescribed.peek().is_none() {
        return merged;
    }

    merged.map_type_union(|mut union| {
        union.types.to_mut().extend(undescribed);
        union
    })
}

pub fn settle_docblock_type(
    type_metadata: &mut Option<TypeMetadata>,
    real_type: Option<&TypeMetadata>,
    overruled_docblock_type: &mut Option<Box<TypeMetadata>>,
) {
    let overruled = type_metadata.take_if(|metadata| {
        metadata.from_docblock
            && !metadata.inferred
            && !metadata.type_union.types.iter().any(|atomic| matches!(atomic, TAtomic::Reference(_)))
            && lies_outside_native(metadata, real_type)
    });

    if let Some(docblock_type) = overruled {
        *type_metadata = real_type.cloned();
        *overruled_docblock_type = Some(Box::new(docblock_type));
    }
}

pub fn lies_outside_native(docblock_type: &TypeMetadata, real_type: Option<&TypeMetadata>) -> bool {
    let documented = docblock_type.type_union.types.as_ref();
    let names_only_null = documented.iter().all(TAtomic::is_null);

    real_type.is_some_and(|real_type| {
        documented.iter().filter(|atomic| names_only_null || !atomic.is_null()).all(|documented_atomic| {
            !real_type.type_union.types.iter().any(|native_atomic| native_overlaps(native_atomic, documented_atomic))
        })
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Mixed,
    Never,
    Void,
    Null,
    Bool,
    True,
    False,
    Int,
    Float,
    String,
    AnyScalar,
    Array,
    Iterable,
    Object,
    Callable,
    Resource,
}

fn kind_of(atomic: &TAtomic) -> Option<Kind> {
    Some(match atomic {
        TAtomic::Mixed(_) => Kind::Mixed,
        TAtomic::Never => Kind::Never,
        TAtomic::Void => Kind::Void,
        TAtomic::Null => Kind::Null,
        TAtomic::Scalar(TScalar::Bool(boolean)) if boolean.is_true() => Kind::True,
        TAtomic::Scalar(TScalar::Bool(boolean)) if boolean.is_false() => Kind::False,
        TAtomic::Scalar(TScalar::Bool(_)) => Kind::Bool,
        TAtomic::Scalar(TScalar::Integer(_)) => Kind::Int,
        TAtomic::Scalar(TScalar::Float(_)) => Kind::Float,
        TAtomic::Scalar(TScalar::String(_) | TScalar::ClassLikeString(_)) => Kind::String,
        TAtomic::Scalar(_) => Kind::AnyScalar,
        TAtomic::Array(_) => Kind::Array,
        TAtomic::Iterable(_) => Kind::Iterable,
        TAtomic::Object(_) | TAtomic::Reference(TReference::Symbol { .. }) => Kind::Object,
        TAtomic::Callable(_) => Kind::Callable,
        TAtomic::Resource(_) => Kind::Resource,
        _ => return None,
    })
}

fn class_name(atomic: &TAtomic) -> Option<&[u8]> {
    match atomic {
        TAtomic::Reference(TReference::Symbol { name, .. }) => Some(name.as_bytes()),
        TAtomic::Object(TObject::Named(named)) => Some(named.name.as_bytes()),
        _ => None,
    }
}

fn native_contains(native: &TAtomic, documented: &TAtomic) -> bool {
    let (Some(native_kind), Some(documented_kind)) = (kind_of(native), kind_of(documented)) else {
        return false;
    };

    if documented_kind == Kind::Never {
        return true;
    }

    match native_kind {
        Kind::Mixed => true,
        Kind::Bool => matches!(documented_kind, Kind::Bool | Kind::True | Kind::False),
        Kind::Iterable => matches!(documented_kind, Kind::Iterable | Kind::Array),
        Kind::Object => match class_name(native) {
            Some(native_name) => {
                class_name(documented).is_some_and(|documented_name| documented_name.eq_ignore_ascii_case(native_name))
            }
            None => documented_kind == Kind::Object,
        },
        _ => native_kind == documented_kind,
    }
}

fn native_overlaps(native: &TAtomic, documented: &TAtomic) -> bool {
    if native_contains(native, documented) {
        return true;
    }

    let (Some(native_kind), Some(documented_kind)) = (kind_of(native), kind_of(documented)) else {
        return true;
    };

    matches!(
        (native_kind, documented_kind),
        (Kind::Bool | Kind::True | Kind::False | Kind::Int | Kind::Float | Kind::String, Kind::AnyScalar)
            | (Kind::True | Kind::False, Kind::Bool)
            | (Kind::Object, Kind::Object | Kind::Iterable | Kind::Callable)
            | (Kind::Iterable, Kind::Object | Kind::Callable)
            | (Kind::Callable, Kind::String | Kind::Array | Kind::Iterable | Kind::Object)
            | (Kind::String, Kind::Callable)
            | (Kind::Array, Kind::Callable | Kind::Iterable)
            | (Kind::Void, Kind::Null)
    ) || (documented_kind == Kind::Mixed && native_kind != Kind::Never)
}

/// Merges a docblock type with a real type, preserving nullability from the real type.
///
/// If the real type is nullable but the docblock type is not, this function makes
/// the docblock type nullable. This ensures that the actual signature's nullability
/// is respected even when a more specific type is provided in the docblock.
///
/// # Examples
///
/// - Real: `?string`, Docblock: `non-empty-string` → Result: `?non-empty-string`
/// - Real: `null|int`, Docblock: `int` → Result: `null|int`
/// - Real: `string`, Docblock: `non-empty-string` → Result: `non-empty-string`
///
/// # Arguments
///
/// * `docblock_type` - The type from the @param, @var, or @return annotation
/// * `real_type` - The actual type from the code signature (if any)
///
/// # Returns
///
/// The docblock type, potentially modified to be nullable if the real type was nullable
#[inline]
pub fn merge_type_preserving_nullability(
    docblock_type: TypeMetadata,
    real_type: Option<&TypeMetadata>,
) -> TypeMetadata {
    if docblock_type.type_union.types.iter().any(|t| t.is_conditional()) {
        return docblock_type;
    }

    if real_type.is_some_and(|tm| tm.type_union.is_nullable()) && !docblock_type.type_union.accepts_null() {
        docblock_type.map_type_union(super::super::ttype::union::TUnion::as_nullable)
    } else {
        docblock_type
    }
}
