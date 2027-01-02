use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use mago_word::Word;
use mago_word::word;

use crate::metadata::CodebaseMetadata;
use crate::metadata::class_like::ClassLikeMetadata;
use crate::misc::GenericParent;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::key::ArrayKey;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::array::list::TList;
use crate::ttype::atomic::derived::TDerived;
use crate::ttype::atomic::derived::intersection::TDerivedIntersection;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
use crate::ttype::atomic::scalar::float::TFloat;
use crate::ttype::atomic::scalar::int::TInteger;
use crate::ttype::atomic::scalar::string::TString;
use crate::ttype::atomic::scalar::string::TStringCasing;
use crate::ttype::atomic::scalar::string::TStringLiteral;
use crate::ttype::comparator::union_comparator;
use crate::ttype::expander::StaticClassType;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::flags::UnionFlags;
use crate::ttype::resolution::TypeResolutionContext;
use crate::ttype::shared::ARRAYKEY_ATOMIC;
use crate::ttype::shared::BOOL_ATOMIC;
use crate::ttype::shared::CALLABLE_STRING_ATOMIC;
use crate::ttype::shared::CLASS_STRING_ATOMIC;
use crate::ttype::shared::CLOSED_RESOURCE_ATOMIC;
use crate::ttype::shared::EMPTY_ATOMIC_SLICE;
use crate::ttype::shared::EMPTY_KEYED_ARRAY_ATOMIC;
use crate::ttype::shared::EMPTY_SCALAR_ATOMIC_SLICE;
use crate::ttype::shared::EMPTY_STRING_ATOMIC;
use crate::ttype::shared::FALSE_ATOMIC;
use crate::ttype::shared::FINITE_FLOAT_ATOMIC;
use crate::ttype::shared::FLOAT_ATOMIC;
use crate::ttype::shared::INT_ATOMIC;
use crate::ttype::shared::INT_FLOAT_ATOMIC_SLICE;
use crate::ttype::shared::INT_STRING_ATOMIC_SLICE;
use crate::ttype::shared::ISSET_FROM_LOOP_MIXED_ATOMIC;
use crate::ttype::shared::LOWERCASE_CALLABLE_STRING_ATOMIC;
use crate::ttype::shared::LOWERCASE_STRING_ATOMIC;
use crate::ttype::shared::MINUS_ONE_INT_ATOMIC;
use crate::ttype::shared::MIXED_ATOMIC;
use crate::ttype::shared::MIXED_CALLABLE_ATOMIC;
use crate::ttype::shared::MIXED_CLOSURE_ATOMIC;
use crate::ttype::shared::MIXED_ITERABLE_ATOMIC;
use crate::ttype::shared::NEGATIVE_INT_ATOMIC;
use crate::ttype::shared::NEVER_ATOMIC;
use crate::ttype::shared::NON_EMPTY_LOWERCASE_STRING_ATOMIC;
use crate::ttype::shared::NON_EMPTY_STRING_ATOMIC;
use crate::ttype::shared::NON_EMPTY_UNSPECIFIED_LITERAL_STRING_ATOMIC;
use crate::ttype::shared::NON_EMPTY_UPPERCASE_STRING_ATOMIC;
use crate::ttype::shared::NON_NEGATIVE_INT_ATOMIC;
use crate::ttype::shared::NON_POSITIVE_INT_ATOMIC;
use crate::ttype::shared::NULL_ATOMIC;
use crate::ttype::shared::NULL_FLOAT_ATOMIC_SLICE;
use crate::ttype::shared::NULL_INT_ATOMIC_SLICE;
use crate::ttype::shared::NULL_OBJECT_ATOMIC_SLICE;
use crate::ttype::shared::NULL_SCALAR_ATOMIC_SLICE;
use crate::ttype::shared::NULL_STRING_ATOMIC_SLICE;
use crate::ttype::shared::NUMERIC_ATOMIC;
use crate::ttype::shared::NUMERIC_STRING_ATOMIC;
use crate::ttype::shared::NUMERIC_TRUTHY_STRING_ATOMIC;
use crate::ttype::shared::OBJECT_ATOMIC;
use crate::ttype::shared::ONE_INT_ATOMIC;
use crate::ttype::shared::OPEN_RESOURCE_ATOMIC;
use crate::ttype::shared::PLACEHOLDER_ATOMIC;
use crate::ttype::shared::POSITIVE_INT_ATOMIC;
use crate::ttype::shared::RESOURCE_ATOMIC;
use crate::ttype::shared::SCALAR_ATOMIC;
use crate::ttype::shared::SIGNUM_RESULT_SLICE;
use crate::ttype::shared::STRING_ATOMIC;
use crate::ttype::shared::TRUE_ATOMIC;
use crate::ttype::shared::TRUTHY_LOWERCASE_STRING_ATOMIC;
use crate::ttype::shared::TRUTHY_MIXED_ATOMIC;
use crate::ttype::shared::TRUTHY_STRING_ATOMIC;
use crate::ttype::shared::TRUTHY_UPPERCASE_STRING_ATOMIC;
use crate::ttype::shared::UNSPECIFIED_LITERAL_FLOAT_ATOMIC;
use crate::ttype::shared::UNSPECIFIED_LITERAL_INT_ATOMIC;
use crate::ttype::shared::UNSPECIFIED_LITERAL_STRING_ATOMIC;
use crate::ttype::shared::UPPERCASE_CALLABLE_STRING_ATOMIC;
use crate::ttype::shared::UPPERCASE_STRING_ATOMIC;
use crate::ttype::shared::VOID_ATOMIC;
use crate::ttype::shared::ZERO_INT_ATOMIC;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

pub mod atomic;
pub mod builder;
pub mod cast;
pub mod combination;
pub mod combiner;
pub mod comparator;
pub mod display;
pub mod error;
pub mod expander;
pub mod flags;
mod read;
pub mod resolution;
pub mod shared;
pub mod template;
pub mod union;

pub use read::intersect_read_types;

/// A reference to a type in the type system, which can be either a union or an atomic type.
#[derive(Clone, Copy, Debug)]
pub enum TypeRef<'ty> {
    Union(&'ty TUnion),
    Atomic(&'ty TAtomic),
}

/// A trait to be implemented by all types in the type system.
pub trait TType {
    /// Returns a vector of child type nodes that this type contains.
    fn get_child_nodes(&self) -> Vec<TypeRef<'_>> {
        let mut children = Vec::new();
        self.append_child_nodes(&mut children);
        children
    }

    /// Appends direct children without allocating a separate vector.
    fn append_child_nodes<'types>(&'types self, _children: &mut Vec<TypeRef<'types>>) {}

    /// Returns a vector of all child type nodes, including nested ones.
    fn get_all_child_nodes(&self) -> Vec<TypeRef<'_>> {
        let mut child_nodes = self.get_child_nodes();
        let mut all_child_nodes = Vec::with_capacity(16);

        while let Some(child_node) = child_nodes.pop() {
            match child_node {
                TypeRef::Union(union) => union.append_child_nodes(&mut child_nodes),
                TypeRef::Atomic(atomic) => atomic.append_child_nodes(&mut child_nodes),
            }
            all_child_nodes.push(child_node);
        }

        all_child_nodes
    }

    /// Checks child type nodes in depth-first order, stopping at the first match.
    fn any_child_node(&self, mut predicate: impl FnMut(TypeRef<'_>) -> bool) -> bool
    where
        Self: Sized,
    {
        let mut child_nodes = self.get_child_nodes();

        while let Some(child_node) = child_nodes.pop() {
            if predicate(child_node) {
                return true;
            }

            match child_node {
                TypeRef::Union(union) => union.append_child_nodes(&mut child_nodes),
                TypeRef::Atomic(atomic) => atomic.append_child_nodes(&mut child_nodes),
            }
        }

        false
    }

    /// Checks if this type can have intersection types (`&B&S`).
    fn can_be_intersected(&self) -> bool {
        false
    }

    /// Returns a slice of the additional intersection types (`&B&S`), if any. Contains boxed atomic types.
    fn get_intersection_types(&self) -> Option<&[TAtomic]> {
        None
    }

    /// Returns a mutable slice of the additional intersection types (`&B&S`), if any. Contains boxed atomic types.
    fn get_intersection_types_mut(&mut self) -> Option<&mut Vec<TAtomic>> {
        None
    }

    /// Checks if this type has intersection types.
    fn has_intersection_types(&self) -> bool {
        false
    }

    /// Adds an intersection type to this type.
    ///
    /// Returns `true` if the intersection type was added successfully,
    ///  or `false` if this type does not support intersection types.
    fn add_intersection_type(&mut self, _intersection_type: TAtomic) -> bool {
        false
    }

    fn needs_population(&self) -> bool {
        false
    }

    fn is_expandable(&self) -> bool {
        false
    }

    /// Returns true if this type has complex structure that benefits from
    /// multiline formatting when used as a generic parameter.
    fn is_complex(&self) -> bool {
        false
    }

    /// Return a human-readable atom for this type, which is
    /// suitable for use in error messages or debugging.
    ///
    /// The resulting identifier must be unique for the type,
    /// but it does not have to be globally unique.
    fn get_id(&self) -> Word;

    fn get_pretty_id(&self) -> Word {
        self.get_pretty_id_with_indent(0)
    }

    fn get_pretty_id_with_indent(&self, _indent: usize) -> Word {
        self.get_id()
    }
}

/// Implements the `TType` trait for `TypeRef`.
impl<'ty> TType for TypeRef<'ty> {
    fn get_child_nodes(&self) -> Vec<TypeRef<'ty>> {
        match self {
            TypeRef::Union(ttype) => ttype.get_child_nodes(),
            TypeRef::Atomic(ttype) => ttype.get_child_nodes(),
        }
    }

    fn append_child_nodes<'types>(&'types self, children: &mut Vec<TypeRef<'types>>) {
        match self {
            TypeRef::Union(ttype) => ttype.append_child_nodes(children),
            TypeRef::Atomic(ttype) => ttype.append_child_nodes(children),
        }
    }

    fn can_be_intersected(&self) -> bool {
        match self {
            TypeRef::Union(ttype) => ttype.can_be_intersected(),
            TypeRef::Atomic(ttype) => ttype.can_be_intersected(),
        }
    }

    fn get_intersection_types(&self) -> Option<&[TAtomic]> {
        match self {
            TypeRef::Union(ttype) => ttype.get_intersection_types(),
            TypeRef::Atomic(ttype) => ttype.get_intersection_types(),
        }
    }

    fn has_intersection_types(&self) -> bool {
        match self {
            TypeRef::Union(ttype) => ttype.has_intersection_types(),
            TypeRef::Atomic(ttype) => ttype.has_intersection_types(),
        }
    }

    fn needs_population(&self) -> bool {
        match self {
            TypeRef::Union(ttype) => ttype.needs_population(),
            TypeRef::Atomic(ttype) => ttype.needs_population(),
        }
    }

    fn is_expandable(&self) -> bool {
        match self {
            TypeRef::Union(ttype) => ttype.is_expandable(),
            TypeRef::Atomic(ttype) => ttype.is_expandable(),
        }
    }

    fn is_complex(&self) -> bool {
        match self {
            TypeRef::Union(ttype) => ttype.is_complex(),
            TypeRef::Atomic(ttype) => ttype.is_complex(),
        }
    }

    fn get_id(&self) -> Word {
        match self {
            TypeRef::Union(ttype) => ttype.get_id(),
            TypeRef::Atomic(ttype) => ttype.get_id(),
        }
    }

    fn get_pretty_id_with_indent(&self, indent: usize) -> Word {
        match self {
            TypeRef::Union(ttype) => ttype.get_pretty_id_with_indent(indent),
            TypeRef::Atomic(ttype) => ttype.get_pretty_id_with_indent(indent),
        }
    }
}

impl<'ty> From<&'ty TUnion> for TypeRef<'ty> {
    fn from(reference: &'ty TUnion) -> Self {
        TypeRef::Union(reference)
    }
}

impl<'ty> From<&'ty TAtomic> for TypeRef<'ty> {
    fn from(reference: &'ty TAtomic) -> Self {
        TypeRef::Atomic(reference)
    }
}

/// Creates a `TUnion` from a `TInteger`, using a canonical static type where possible.
///
/// This function is a key optimization point. It checks if the provided `TInteger`
/// matches a common, reusable form (like "any integer" or "a positive integer").
/// If it does, it returns a zero-allocation `TUnion` that borrows a static,
/// shared instance.
///
/// For specific literal values or ranges that do not have a canonical static
/// representation, it falls back to creating a new, owned `TUnion`, which
/// involves a heap allocation.
#[must_use]
pub fn get_union_from_integer(integer: &TInteger) -> TUnion {
    if integer.is_unspecified() {
        return get_int();
    }

    if integer.is_positive() {
        return get_positive_int();
    }

    if integer.is_negative() {
        return get_negative_int();
    }

    if integer.is_non_negative() {
        return get_non_negative_int();
    }

    if integer.is_non_positive() {
        return get_non_positive_int();
    }

    TUnion::from_single(Cow::Owned(TAtomic::Scalar(TScalar::Integer(*integer))))
}

#[inline]
#[must_use]
pub fn wrap_atomic(tinner: TAtomic) -> TUnion {
    TUnion::from_single(Cow::Owned(tinner))
}

#[inline]
#[must_use]
pub fn get_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(INT_ATOMIC))
}

/// PHP stores a decimal integer string key such as `'12'` as the integer `12`, so a
/// non-literal `numeric-string` key may also be an `int`.
#[must_use]
pub fn widen_numeric_string_key(key: &TUnion) -> Option<TUnion> {
    let integers = integer_string_keys_as_int(key);
    let key = integers.as_ref().unwrap_or(key);
    let has_numeric_string = key.types.iter().any(|atomic| {
        matches!(
            atomic,
            TAtomic::Scalar(TScalar::String(string))
                if string.is_numeric && string.literal.is_none() && string.is_decimal_int.is_none()
        )
    });

    if !has_numeric_string || key.types.contains(INT_ATOMIC) {
        return integers;
    }

    let mut types = key.types.to_vec();
    types.push(INT_ATOMIC.clone());

    Some(key.clone_with_types(types))
}

#[must_use]
pub fn integer_string_keys_as_int(key: &TUnion) -> Option<TUnion> {
    let as_int = |atomic: &TAtomic| match atomic {
        TAtomic::Scalar(TScalar::String(string)) if string.get_decimal_int() == Some(true) => {
            Some(match atomic.to_array_key() {
                Some(ArrayKey::Integer(value)) => TAtomic::Scalar(TScalar::literal_int(value)),
                _ => INT_ATOMIC.clone(),
            })
        }
        _ => None,
    };

    if !key.types.iter().any(|atomic| as_int(atomic).is_some()) {
        return None;
    }

    let mut types = Vec::with_capacity(key.types.len());
    for atomic in key.types.iter() {
        let atomic = as_int(atomic).unwrap_or_else(|| atomic.clone());
        if !types.contains(&atomic) {
            types.push(atomic);
        }
    }

    Some(key.clone_with_types(types))
}

#[inline]
#[must_use]
pub fn get_positive_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(POSITIVE_INT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_negative_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NEGATIVE_INT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_non_positive_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NON_POSITIVE_INT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_non_negative_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NON_NEGATIVE_INT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_non_zero_int() -> TUnion {
    TUnion::from_vec(vec![
        TAtomic::Scalar(TScalar::Integer(TInteger::negative())),
        TAtomic::Scalar(TScalar::Integer(TInteger::positive())),
    ])
}

#[inline]
#[must_use]
pub fn get_unspecified_literal_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(UNSPECIFIED_LITERAL_INT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_unspecified_literal_float() -> TUnion {
    TUnion::from_single(Cow::Borrowed(UNSPECIFIED_LITERAL_FLOAT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_finite_float() -> TUnion {
    TUnion::from_single(Cow::Borrowed(FINITE_FLOAT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_int_range(from: Option<i64>, to: Option<i64>) -> TUnion {
    let atomic = match (from, to) {
        (Some(from), Some(to)) => TAtomic::Scalar(TScalar::Integer(TInteger::from_bounds(Some(from), Some(to)))),
        (Some(from), None) => {
            if 0 == from {
                return get_non_negative_int();
            }

            if 1 == from {
                return get_positive_int();
            }

            TAtomic::Scalar(TScalar::Integer(TInteger::From(from)))
        }
        (None, Some(to)) => {
            if 0 == to {
                return get_non_positive_int();
            }

            if -1 == to {
                return get_negative_int();
            }

            TAtomic::Scalar(TScalar::Integer(TInteger::To(to)))
        }
        (None, None) => return get_int(),
    };

    TUnion::from_single(Cow::Owned(atomic))
}

/// Returns a zero-allocation `TUnion` for the type `-1|0|1`.
#[inline]
#[must_use]
pub fn get_signum_result() -> TUnion {
    TUnion::new(Cow::Borrowed(SIGNUM_RESULT_SLICE))
}

/// Returns a zero-allocation `TUnion` for the integer literal `1`.
#[inline]
#[must_use]
pub fn get_one_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(ONE_INT_ATOMIC))
}

/// Returns a zero-allocation `TUnion` for the integer literal `0`.
#[inline]
#[must_use]
pub fn get_zero_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(ZERO_INT_ATOMIC))
}

/// Returns a zero-allocation `TUnion` for the integer literal `-1`.
#[inline]
#[must_use]
pub fn get_minus_one_int() -> TUnion {
    TUnion::from_single(Cow::Borrowed(MINUS_ONE_INT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_literal_int(value: i64) -> TUnion {
    if value == 0 {
        return get_zero_int();
    }

    if value == 1 {
        return get_one_int();
    }

    if value == -1 {
        return get_minus_one_int();
    }

    TUnion::from_single(Cow::Owned(TAtomic::Scalar(TScalar::literal_int(value))))
}

#[inline]
#[must_use]
pub fn get_int_or_float() -> TUnion {
    TUnion::new(Cow::Borrowed(INT_FLOAT_ATOMIC_SLICE))
}

#[inline]
#[must_use]
pub fn get_int_or_string() -> TUnion {
    TUnion::new(Cow::Borrowed(INT_STRING_ATOMIC_SLICE))
}

#[inline]
#[must_use]
pub fn get_nullable_int() -> TUnion {
    TUnion::new(Cow::Borrowed(NULL_INT_ATOMIC_SLICE))
}

#[inline]
#[must_use]
pub fn get_nullable_float() -> TUnion {
    TUnion::new(Cow::Borrowed(NULL_FLOAT_ATOMIC_SLICE))
}

#[inline]
#[must_use]
pub fn get_nullable_object() -> TUnion {
    TUnion::new(Cow::Borrowed(NULL_OBJECT_ATOMIC_SLICE))
}

#[inline]
#[must_use]
pub fn get_nullable_string() -> TUnion {
    TUnion::new(Cow::Borrowed(NULL_STRING_ATOMIC_SLICE))
}

#[inline]
#[must_use]
pub fn get_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(STRING_ATOMIC))
}

/// Returns a zero-allocation `TUnion` for a `string` with the specified properties.
///
/// This function maps all possible boolean property combinations to a canonical,
/// static `TAtomic` instance, avoiding heap allocations for common string types.
#[must_use]
#[allow(clippy::fn_params_excessive_bools)]
pub fn get_string_with_props(
    is_numeric: bool,
    is_truthy: bool,
    is_non_empty: bool,
    is_callable: bool,
    casing: TStringCasing,
) -> TUnion {
    if is_callable {
        return match casing {
            TStringCasing::Lowercase => TUnion::from_single(Cow::Borrowed(LOWERCASE_CALLABLE_STRING_ATOMIC)),
            TStringCasing::Uppercase => TUnion::from_single(Cow::Borrowed(UPPERCASE_CALLABLE_STRING_ATOMIC)),
            TStringCasing::Unspecified => TUnion::from_single(Cow::Borrowed(CALLABLE_STRING_ATOMIC)),
        };
    }

    let atomic_ref = match (is_numeric, is_truthy, is_non_empty, casing) {
        // is_numeric = true
        (true, true, _, _) => NUMERIC_TRUTHY_STRING_ATOMIC,
        (true, false, _, _) => NUMERIC_STRING_ATOMIC,
        // is_numeric = false, is_truthy = true
        (false, true, _, TStringCasing::Unspecified) => TRUTHY_STRING_ATOMIC,
        (false, true, _, TStringCasing::Uppercase) => TRUTHY_UPPERCASE_STRING_ATOMIC,
        (false, true, _, TStringCasing::Lowercase) => TRUTHY_LOWERCASE_STRING_ATOMIC,
        // is_numeric = false, is_truthy = false
        (false, false, false, TStringCasing::Unspecified) => STRING_ATOMIC,
        (false, false, false, TStringCasing::Uppercase) => UPPERCASE_STRING_ATOMIC,
        (false, false, false, TStringCasing::Lowercase) => LOWERCASE_STRING_ATOMIC,
        (false, false, true, TStringCasing::Unspecified) => NON_EMPTY_STRING_ATOMIC,
        (false, false, true, TStringCasing::Uppercase) => NON_EMPTY_UPPERCASE_STRING_ATOMIC,
        (false, false, true, TStringCasing::Lowercase) => NON_EMPTY_LOWERCASE_STRING_ATOMIC,
    };

    TUnion::from_single(Cow::Borrowed(atomic_ref))
}

#[inline]
#[must_use]
pub fn get_class_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(CLASS_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_literal_string(value: Word) -> TUnion {
    TUnion::from_single(Cow::Owned(TAtomic::Scalar(TScalar::literal_string(value))))
}

#[inline]
#[must_use]
pub fn get_float() -> TUnion {
    TUnion::from_single(Cow::Borrowed(FLOAT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_literal_float(v: f64) -> TUnion {
    TUnion::from_single(Cow::Owned(TAtomic::Scalar(TScalar::literal_float(v))))
}

#[inline]
#[must_use]
pub fn get_mixed() -> TUnion {
    TUnion::from_single(Cow::Borrowed(MIXED_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_truthy_mixed() -> TUnion {
    TUnion::from_single(Cow::Borrowed(TRUTHY_MIXED_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_isset_from_mixed_mixed() -> TUnion {
    TUnion::from_single(Cow::Borrowed(ISSET_FROM_LOOP_MIXED_ATOMIC))
}

#[must_use]
pub fn get_mixed_maybe_from_loop(from_loop_isset: bool) -> TUnion {
    if from_loop_isset { get_isset_from_mixed_mixed() } else { get_mixed() }
}

#[inline]
#[must_use]
pub fn get_never() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NEVER_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_resource() -> TUnion {
    TUnion::from_single(Cow::Borrowed(RESOURCE_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_closed_resource() -> TUnion {
    TUnion::from_single(Cow::Borrowed(CLOSED_RESOURCE_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_open_resource() -> TUnion {
    TUnion::from_single(Cow::Borrowed(OPEN_RESOURCE_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_placeholder() -> TUnion {
    TUnion::from_single(Cow::Borrowed(PLACEHOLDER_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_void() -> TUnion {
    TUnion::from_single(Cow::Borrowed(VOID_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_null() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NULL_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_undefined_null() -> TUnion {
    let mut null = TUnion::from_single(Cow::Borrowed(NULL_ATOMIC));
    null.set_possibly_undefined(true, None);
    null
}

#[inline]
#[must_use]
pub fn get_arraykey() -> TUnion {
    TUnion::from_single(Cow::Borrowed(ARRAYKEY_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_bool() -> TUnion {
    TUnion::from_single(Cow::Borrowed(BOOL_ATOMIC))
}

/// PHP stores an int written to a slot declared `float` (and not `int`) as a float: a typed property, or a class
/// constant.
#[must_use]
pub fn store_ints_as_floats(declared: &TUnion, value: TUnion) -> TUnion {
    if !declared.has_float() || declared.types.iter().any(TAtomic::is_int) || !value.types.iter().any(TAtomic::is_int) {
        return value;
    }

    let types = value
        .types
        .iter()
        .map(|atomic| match atomic {
            TAtomic::Scalar(TScalar::Integer(integer)) => TAtomic::Scalar(TScalar::Float(
                integer.get_literal_value().map_or_else(TFloat::general, |literal| TFloat::literal(literal as f64)),
            )),
            atomic => atomic.clone(),
        })
        .collect();

    TUnion::from_vec(types)
}

#[inline]
#[must_use]
pub fn get_false() -> TUnion {
    TUnion::from_single(Cow::Borrowed(FALSE_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_true() -> TUnion {
    TUnion::from_single(Cow::Borrowed(TRUE_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_object() -> TUnion {
    TUnion::from_single(Cow::Borrowed(OBJECT_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_numeric() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NUMERIC_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_callable_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(CALLABLE_STRING_ATOMIC))
}

#[must_use]
pub fn get_numeric_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NUMERIC_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_lowercase_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(LOWERCASE_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_non_empty_lowercase_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NON_EMPTY_LOWERCASE_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_uppercase_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(UPPERCASE_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_non_empty_uppercase_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NON_EMPTY_UPPERCASE_STRING_ATOMIC))
}

/// The `callable-array` type: `list{object|class-string, non-empty-string}`.
#[must_use]
pub fn get_callable_array() -> TAtomic {
    TAtomic::Array(TArray::List(TList {
        element_type: Arc::new(get_never()),
        known_elements: Some(Arc::new(std::collections::BTreeMap::from([
            (
                0,
                (
                    false,
                    TUnion::from_vec(vec![TAtomic::Object(TObject::Any), TAtomic::Scalar(TScalar::class_string())]),
                ),
            ),
            (1, (false, get_non_empty_string())),
        ]))),
        known_count: None,
        non_empty: true,
    }))
}

#[inline]
#[must_use]
pub fn get_non_empty_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NON_EMPTY_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_empty_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(&EMPTY_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_truthy_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(TRUTHY_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_unspecified_literal_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(UNSPECIFIED_LITERAL_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_non_empty_unspecified_literal_string() -> TUnion {
    TUnion::from_single(Cow::Borrowed(NON_EMPTY_UNSPECIFIED_LITERAL_STRING_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_scalar() -> TUnion {
    TUnion::from_single(Cow::Borrowed(SCALAR_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_nullable_scalar() -> TUnion {
    TUnion::new(Cow::Borrowed(NULL_SCALAR_ATOMIC_SLICE))
}

#[inline]
#[must_use]
pub fn get_mixed_iterable() -> TUnion {
    TUnion::from_single(Cow::Borrowed(&MIXED_ITERABLE_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_empty_keyed_array() -> TUnion {
    TUnion::from_single(Cow::Borrowed(&EMPTY_KEYED_ARRAY_ATOMIC))
}

/// The `empty` type: every value for which PHP's `empty()` returns true,
/// i.e. `null|0|0.0|'0'|''|false|array{}`.
#[inline]
#[must_use]
pub fn get_empty() -> TUnion {
    TUnion::new(Cow::Borrowed(EMPTY_ATOMIC_SLICE.as_slice()))
}

/// The `empty-scalar` type: every scalar for which PHP's `empty()` returns
/// true, i.e. `0|0.0|'0'|''|false`.
#[inline]
#[must_use]
pub fn get_empty_scalar() -> TUnion {
    TUnion::new(Cow::Borrowed(EMPTY_SCALAR_ATOMIC_SLICE.as_slice()))
}

#[inline]
#[must_use]
pub fn get_mixed_list() -> TUnion {
    get_list(get_mixed())
}

#[inline]
#[must_use]
pub fn get_mixed_keyed_array() -> TUnion {
    get_keyed_array(get_arraykey(), get_mixed())
}

#[inline]
#[must_use]
pub fn get_mixed_callable() -> TUnion {
    TUnion::from_single(Cow::Borrowed(&MIXED_CALLABLE_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_mixed_closure() -> TUnion {
    TUnion::from_single(Cow::Borrowed(&MIXED_CLOSURE_ATOMIC))
}

#[inline]
#[must_use]
pub fn get_named_object(name: Word, type_resolution_context: Option<&TypeResolutionContext>) -> TUnion {
    if let Some(type_resolution_context) = type_resolution_context
        && let Some(defining_entities) = type_resolution_context.get_template_definition(name)
    {
        let first = &defining_entities[0];
        return wrap_atomic(TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
            kind: TClassLikeStringKind::Class,
            parameter_name: name,
            defining_entity: first.defining_entity,
            constraint: Arc::new((*(first.constraint.get_single())).clone()),
        })));
    }

    wrap_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(name))))
}

#[inline]
#[must_use]
pub fn get_list(element_type: TUnion) -> TUnion {
    wrap_atomic(TAtomic::Array(TArray::List(TList::new(Arc::new(element_type)))))
}

#[inline]
#[must_use]
pub fn get_non_empty_list(element_type: TUnion) -> TUnion {
    wrap_atomic(TAtomic::Array(TArray::List(TList::new_non_empty(Arc::new(element_type)))))
}

#[inline]
#[must_use]
pub fn get_keyed_array(key_parameter: TUnion, value_parameter: TUnion) -> TUnion {
    wrap_atomic(TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
        Arc::new(key_parameter),
        Arc::new(value_parameter),
    ))))
}

#[inline]
#[must_use]
pub fn add_optional_union_type(base_type: TUnion, maybe_type: Option<&TUnion>, codebase: &CodebaseMetadata) -> TUnion {
    if let Some(type_2) = maybe_type {
        add_union_type(base_type, type_2, codebase, combiner::CombinerOptions::default())
    } else {
        base_type
    }
}

/// Reference-counted variant of [`add_optional_union_type`].
#[must_use]
pub fn add_optional_union_type_rc(
    base_type: &Rc<TUnion>,
    maybe_type: Option<&TUnion>,
    codebase: &CodebaseMetadata,
) -> Rc<TUnion> {
    match maybe_type {
        Some(type_2) if base_type.as_ref() == type_2 => Rc::clone(base_type),
        Some(type_2) => Rc::new(add_unequal_union_type_inner(
            (**base_type).clone(),
            type_2,
            codebase,
            combiner::CombinerOptions::default(),
            false,
        )),
        None => Rc::clone(base_type),
    }
}

#[inline]
#[must_use]
pub fn combine_optional_union_types(
    type_1: Option<&TUnion>,
    type_2: Option<&TUnion>,
    codebase: &CodebaseMetadata,
) -> TUnion {
    match (type_1, type_2) {
        (Some(type_1), Some(type_2)) => {
            combine_union_types(type_1, type_2, codebase, combiner::CombinerOptions::default())
        }
        (Some(type_1), None) => type_1.clone(),
        (None, Some(type_2)) => type_2.clone(),
        (None, None) => get_mixed(),
    }
}

/// Reference-counted variant of [`combine_union_types`].
#[inline]
#[must_use]
pub fn combine_union_types_rc(
    type_1: &Rc<TUnion>,
    type_2: &Rc<TUnion>,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
) -> Rc<TUnion> {
    if type_1 == type_2 {
        return if type_2.from_docblock() && !type_1.from_docblock() {
            Rc::new((**type_1).clone().with_from_docblock(true))
        } else {
            Rc::clone(type_1)
        };
    }

    Rc::new(combine_unequal_union_types_inner(type_1, type_2, codebase, options, false))
}

/// Combines types, moving the first union's atoms when it has one owner.
#[inline]
#[must_use]
pub fn combine_owned_union_types_rc(
    type_1: Rc<TUnion>,
    type_2: &Rc<TUnion>,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
) -> Rc<TUnion> {
    if type_1 == *type_2 {
        if type_2.from_docblock() && !type_1.from_docblock() {
            return Rc::new(Rc::unwrap_or_clone(type_1).with_from_docblock(true));
        }

        return type_1;
    }

    let combined = match Rc::try_unwrap(type_1) {
        Ok(type_1) => combine_unequal_union_types_cow(Cow::Owned(type_1), type_2, codebase, options, false),
        Err(type_1) => combine_unequal_union_types_inner(&type_1, type_2, codebase, options, false),
    };

    Rc::new(combined)
}

#[inline]
#[must_use]
pub fn combine_union_types(
    type_1: &TUnion,
    type_2: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
) -> TUnion {
    combine_union_types_inner(type_1, type_2, codebase, options, false)
}

#[inline]
#[must_use]
pub fn combine_union_types_preserving_array_shapes(
    type_1: &TUnion,
    type_2: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
) -> TUnion {
    combine_union_types_inner(type_1, type_2, codebase, options, true)
}

fn combine_union_types_inner(
    type_1: &TUnion,
    type_2: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
    preserve_array_shapes: bool,
) -> TUnion {
    if type_1 == type_2 {
        return type_1.clone().with_from_docblock(type_2.from_docblock());
    }

    combine_unequal_union_types_inner(type_1, type_2, codebase, options, preserve_array_shapes)
}

fn combine_unequal_union_types_inner(
    type_1: &TUnion,
    type_2: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
    preserve_array_shapes: bool,
) -> TUnion {
    combine_unequal_union_types_cow(Cow::Borrowed(type_1), type_2, codebase, options, preserve_array_shapes)
}

fn combine_unequal_union_types_cow(
    type_1: Cow<'_, TUnion>,
    type_2: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
    preserve_array_shapes: bool,
) -> TUnion {
    let flags_1 = type_1.flags;
    let ignore_falsable_issues = keeps_ignore_flag(
        flags_1.contains(UnionFlags::IGNORE_FALSABLE_ISSUES),
        type_2.ignore_falsable_issues(),
        || type_1.types.iter().any(TAtomic::is_falsable),
        || type_2.types.iter().any(TAtomic::is_falsable),
    );
    let ignore_nullable_issues = keeps_ignore_flag(
        flags_1.contains(UnionFlags::IGNORE_NULLABLE_ISSUES),
        type_2.ignore_nullable_issues(),
        || type_1.has_null(),
        || type_2.has_null(),
    );
    let mut combined_type = if type_1.is_never() || type_1.is_never_template() {
        type_2.clone()
    } else if type_2.is_never() || type_2.is_never_template() {
        type_1.into_owned()
    } else if type_1.is_vanilla_mixed() && type_2.is_vanilla_mixed() {
        get_mixed_maybe_from_loop(type_1.types.iter().chain(type_2.types.iter()).all(TAtomic::is_mixed_isset_from_loop))
    } else {
        let mut all_atomic_types = match type_1 {
            Cow::Borrowed(type_1) => type_1.types.to_vec(),
            Cow::Owned(type_1) => type_1.types.into_owned(),
        };

        all_atomic_types.extend(type_2.types.iter().cloned());

        let types = if all_atomic_types
            .iter()
            .all(|atomic| matches!(atomic, TAtomic::Object(TObject::Enum(r#enum)) if r#enum.case.is_some()))
        {
            all_atomic_types.sort();
            all_atomic_types.dedup();
            all_atomic_types
        } else if preserve_array_shapes {
            combiner::combine_preserving_array_shapes(all_atomic_types, codebase, options)
        } else {
            combiner::combine(all_atomic_types, codebase, options)
        };

        let mut result = TUnion::from_vec(types);

        if flags_1.contains(UnionFlags::HAD_TEMPLATE) && type_2.had_template() {
            result.set_had_template(true);
        }

        if flags_1.contains(UnionFlags::REFERENCE_FREE) && type_2.reference_free() {
            result.set_reference_free(true);
        }

        result
    };

    if flags_1.contains(UnionFlags::POSSIBLY_UNDEFINED) || type_2.possibly_undefined() {
        combined_type.set_possibly_undefined(true, None);
    }

    if flags_1.contains(UnionFlags::POSSIBLY_UNDEFINED_FROM_TRY) || type_2.possibly_undefined_from_try() {
        combined_type.set_possibly_undefined_from_try(true);
    }

    if flags_1.contains(UnionFlags::UNPROVEN_ITEM) || type_2.unproven_item() {
        combined_type.set_unproven_item(true);
    }

    if ignore_falsable_issues {
        combined_type.set_ignore_falsable_issues(true);
    }

    if ignore_nullable_issues {
        combined_type.set_ignore_nullable_issues(true);
    }

    if flags_1.contains(UnionFlags::FROM_DOCBLOCK) || type_2.from_docblock() {
        combined_type.set_from_docblock(true);
    }

    combined_type
}

#[inline]
#[must_use]
pub fn add_union_type(
    base_type: TUnion,
    other_type: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
) -> TUnion {
    add_union_type_inner(base_type, other_type, codebase, options, false)
}

#[inline]
#[must_use]
pub fn add_union_type_preserving_array_shapes(
    base_type: TUnion,
    other_type: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
) -> TUnion {
    add_union_type_inner(base_type, other_type, codebase, options, true)
}

fn add_union_type_inner(
    base_type: TUnion,
    other_type: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
    preserve_array_shapes: bool,
) -> TUnion {
    if &base_type == other_type {
        return base_type.with_from_docblock(other_type.from_docblock());
    }

    add_unequal_union_type_inner(base_type, other_type, codebase, options, preserve_array_shapes)
}

fn add_unequal_union_type_inner(
    base_type: TUnion,
    other_type: &TUnion,
    codebase: &CodebaseMetadata,
    options: combiner::CombinerOptions,
    preserve_array_shapes: bool,
) -> TUnion {
    let original_flags = base_type.flags;
    let ignore_falsable_issues = keeps_ignore_flag(
        original_flags.contains(UnionFlags::IGNORE_FALSABLE_ISSUES),
        other_type.ignore_falsable_issues(),
        || base_type.types.iter().any(TAtomic::is_falsable),
        || other_type.types.iter().any(TAtomic::is_falsable),
    );
    let ignore_nullable_issues = keeps_ignore_flag(
        original_flags.contains(UnionFlags::IGNORE_NULLABLE_ISSUES),
        other_type.ignore_nullable_issues(),
        || base_type.has_null(),
        || other_type.has_null(),
    );
    let mut base_type = if base_type.is_vanilla_mixed() && other_type.is_vanilla_mixed() {
        base_type
    } else {
        combine_unequal_union_types_cow(Cow::Owned(base_type), other_type, codebase, options, preserve_array_shapes)
    };
    base_type.flags = original_flags;

    if !other_type.had_template() {
        base_type.set_had_template(false);
    }

    if !other_type.reference_free() {
        base_type.set_reference_free(false);
    }

    if other_type.possibly_undefined() {
        base_type.set_possibly_undefined(true, None);
    }
    if other_type.possibly_undefined_from_try() {
        base_type.set_possibly_undefined_from_try(true);
    }
    if other_type.unproven_item() {
        base_type.set_unproven_item(true);
    }
    base_type.set_ignore_falsable_issues(ignore_falsable_issues);
    base_type.set_ignore_nullable_issues(ignore_nullable_issues);
    if other_type.from_docblock() {
        base_type.set_from_docblock(true);
    }

    base_type
}

/// An ignored `false` or `null` stays ignored only while the other side has no real one.
fn keeps_ignore_flag(
    ignored_1: bool,
    ignored_2: bool,
    has_1: impl FnOnce() -> bool,
    has_2: impl FnOnce() -> bool,
) -> bool {
    if ignored_1 { ignored_2 || !has_2() } else { ignored_2 && !has_1() }
}

/// An object rules out the array half of `iterable`, so `iterable<K, V>&A` is `Traversable<K, V>&A`.
pub(crate) fn iterable_beside_object_as_traversable(atomic: &TAtomic, other: &TAtomic) -> Option<TAtomic> {
    let TAtomic::Iterable(iterable) = atomic else {
        return None;
    };

    let is_object =
        |atomic: &TAtomic| matches!(atomic, TAtomic::Object(_) | TAtomic::Reference(TReference::Symbol { .. }));
    let other_is_object = is_object(other)
        || matches!(other, TAtomic::GenericParameter(parameter)
            if !parameter.constraint.types.is_empty() && parameter.constraint.types.iter().all(is_object));

    if !other_is_object {
        return None;
    }

    let mut traversable = TNamedObject::new_with_type_parameters(
        word("Traversable"),
        Some(vec![(*iterable.key_type).clone(), (*iterable.value_type).clone()]),
    );
    traversable.intersection_types = iterable.intersection_types.clone().map(Box::new);

    Some(TAtomic::Object(TObject::Named(traversable)))
}

#[must_use]
pub fn intersect_union_types(type_1: &TUnion, type_2: &TUnion, codebase: &CodebaseMetadata) -> Option<TUnion> {
    if type_1 == type_2 {
        return Some(type_1.clone());
    }

    if type_1.is_never() || type_2.is_never() {
        return Some(get_never());
    }

    let mut intersection_performed = false;

    if type_1.is_mixed() {
        if type_2.is_mixed() {
            return Some(get_mixed());
        }

        return Some(type_2.clone());
    } else if type_2.is_mixed() {
        return Some(type_1.clone());
    }

    let mut intersected_atomic_types = vec![];
    for type_1_atomic in type_1.types.iter() {
        for type_2_atomic in type_2.types.iter() {
            if let Some(intersection_atomic) =
                intersect_atomic_types(type_1_atomic, type_2_atomic, codebase, &mut intersection_performed)
            {
                intersected_atomic_types.push(intersection_atomic);
            }
        }
    }

    let mut combined_type: Option<TUnion> = None;
    if !intersected_atomic_types.is_empty() {
        let combined_vec = combiner::combine(intersected_atomic_types, codebase, combiner::CombinerOptions::default());
        if !combined_vec.is_empty() {
            combined_type = Some(TUnion::from_vec(combined_vec));
        }
    }

    // If atomic-level intersection didn't yield a result, check for subtyping at the union level.
    if !intersection_performed {
        if union_comparator::is_contained(codebase, type_1, type_2) {
            combined_type = Some(type_1.clone());
        } else if union_comparator::is_contained(codebase, type_2, type_1) {
            combined_type = Some(type_2.clone());
        }
    }

    if let Some(mut final_type) = combined_type {
        final_type.set_possibly_undefined(
            type_1.possibly_undefined() && type_2.possibly_undefined(),
            Some(type_1.possibly_undefined_from_try() && type_2.possibly_undefined_from_try()),
        );
        final_type.set_unproven_item(type_1.unproven_item() && type_2.unproven_item());
        final_type.set_ignore_falsable_issues(type_1.ignore_falsable_issues() && type_2.ignore_falsable_issues());
        final_type.set_ignore_nullable_issues(type_1.ignore_nullable_issues() && type_2.ignore_nullable_issues());

        return Some(final_type);
    }

    None
}

/// This is the core logic used by `intersect_union_types`.
fn intersect_atomic_types(
    type_1: &TAtomic,
    type_2: &TAtomic,
    codebase: &CodebaseMetadata,
    intersection_performed: &mut bool,
) -> Option<TAtomic> {
    if type_1 == type_2 {
        *intersection_performed = true;
        return Some(type_1.clone());
    }

    if let (TAtomic::Scalar(TScalar::Integer(t1_int)), TAtomic::Scalar(TScalar::Integer(t2_int))) = (type_1, type_2) {
        let (min1, max1) = t1_int.get_bounds();
        let (min2, max2) = t2_int.get_bounds();

        let new_min = match (min1, min2) {
            (Some(m1), Some(m2)) => Some(m1.max(m2)),
            (Some(m), None) | (None, Some(m)) => Some(m),
            (None, None) => None,
        };

        let new_max = match (max1, max2) {
            (Some(m1), Some(m2)) => Some(m1.min(m2)),
            (Some(m), None) | (None, Some(m)) => Some(m),
            (None, None) => None,
        };

        let intersected_int = if let (Some(min), Some(max)) = (new_min, new_max) {
            if min > max {
                return None;
            }

            if min == max { TInteger::Literal(min) } else { TInteger::Range(min, max) }
        } else if let Some(min) = new_min {
            TInteger::From(min)
        } else if let Some(max) = new_max {
            TInteger::To(max)
        } else {
            TInteger::Unspecified
        };

        *intersection_performed = true;
        return Some(TAtomic::Scalar(TScalar::Integer(intersected_int)));
    }

    let t1_union = TUnion::from_atomic(type_1.clone());
    let t2_union = TUnion::from_atomic(type_2.clone());

    let mut narrower_type = None;
    let mut wider_type = None;

    if union_comparator::is_contained(codebase, &t2_union, &t1_union) {
        narrower_type = Some(type_2);
        wider_type = Some(type_1);
    } else if union_comparator::is_contained(codebase, &t1_union, &t2_union) {
        narrower_type = Some(type_1);
        wider_type = Some(type_2);
    }

    if let (Some(narrower), Some(wider)) = (narrower_type, wider_type) {
        *intersection_performed = true;
        let mut result = narrower.clone();

        if narrower.can_be_intersected() && wider.can_be_intersected() {
            add_intersection_parts(&mut result, wider);
        }
        return Some(result);
    }

    if let (
        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { kind, constraint: left })),
        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { kind: right_kind, constraint: right })),
    ) = (type_1, type_2)
        && kind == right_kind
    {
        let constraint = intersect_atomic_types(left, right, codebase, intersection_performed)?;

        return Some(TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType {
            kind: *kind,
            constraint: Arc::new(constraint),
        })));
    }

    if let (TAtomic::Array(left_array), TAtomic::Array(right_array)) = (type_1, type_2) {
        if let (TArray::Keyed(left), TArray::Keyed(right)) = (left_array, right_array)
            && left_array.is_sealed_shape_like(right_array)
            && let (Some(left_items), Some(right_items)) = (&left.known_items, &right.known_items)
        {
            let mut items = BTreeMap::new();
            for (key, (left_optional, left_type)) in left_items.iter() {
                let (right_optional, right_type) = &right_items[key];
                let optional = *left_optional && *right_optional;
                let item_type = intersect_union_types(left_type, right_type, codebase).unwrap_or_else(|| {
                    let mut intersection = TDerivedIntersection::new(left_type.clone());
                    intersection.add_intersection_type(TAtomic::Derived(TDerived::Intersection(
                        TDerivedIntersection::new(right_type.clone()),
                    )));
                    let mut item_type = TUnion::from_atomic(TAtomic::Derived(TDerived::Intersection(intersection)));
                    expander::expand_union(codebase, &mut item_type, &TypeExpansionOptions::default());
                    item_type
                });

                if !item_type.is_never() {
                    items.insert(*key, (optional, item_type));
                } else if !optional {
                    return None;
                }
            }

            *intersection_performed = true;
            let mut shape = left.clone();
            shape.non_empty |= right.non_empty;
            shape.known_items = Some(Arc::new(items));

            return Some(TAtomic::Array(TArray::Keyed(shape)));
        }

        if left_array.has_known_shape() || right_array.has_known_shape() {
            return None;
        }

        let (left_key, left_value) = get_array_parameters(left_array, codebase);
        let (right_key, right_value) = get_array_parameters(right_array, codebase);

        let key = intersect_union_types(&left_key, &right_key, codebase).unwrap_or_else(get_never);
        let value = intersect_union_types(&left_value, &right_value, codebase).unwrap_or_else(get_never);

        let is_list = left_array.is_list() || right_array.is_list();
        let non_empty = left_array.is_non_empty() || right_array.is_non_empty();

        if non_empty && (key.is_never() || value.is_never()) {
            return None;
        }

        *intersection_performed = true;
        let array = if is_list {
            let mut list = TList::new(Arc::new(value));
            list.non_empty = non_empty;
            TArray::List(list)
        } else {
            TArray::Keyed(TKeyedArray::new_with_parameters(Arc::new(key), Arc::new(value)).with_non_empty(non_empty))
        };

        return Some(TAtomic::Array(array));
    }

    if let (TAtomic::Scalar(TScalar::String(s)), TAtomic::Scalar(TScalar::Numeric))
    | (TAtomic::Scalar(TScalar::Numeric), TAtomic::Scalar(TScalar::String(s))) = (type_1, type_2)
    {
        *intersection_performed = true;
        return Some(TAtomic::Scalar(TScalar::String(s.as_numeric(true))));
    }

    if let (TAtomic::Scalar(TScalar::String(s1)), TAtomic::Scalar(TScalar::String(s2))) = (type_1, type_2) {
        if let (Some(v1), Some(v2)) = (&s1.get_known_literal_value(), &s2.get_known_literal_value())
            && v1 != v2
        {
            return None;
        }

        if s1.get_decimal_int().zip(s2.get_decimal_int()).is_some_and(|(left, right)| left != right) {
            return None;
        }

        let combined = TAtomic::Scalar(TScalar::String(TString {
            is_numeric: s1.is_numeric || s2.is_numeric,
            is_truthy: s1.is_truthy || s2.is_truthy,
            is_non_empty: s1.is_non_empty || s2.is_non_empty,
            is_callable: false,
            is_decimal_int: s1.is_decimal_int.or(s2.is_decimal_int),
            casing: match (s1.casing, s2.casing) {
                (TStringCasing::Lowercase, TStringCasing::Lowercase) => TStringCasing::Lowercase,
                (TStringCasing::Uppercase, TStringCasing::Uppercase) => TStringCasing::Uppercase,
                _ => TStringCasing::Unspecified,
            },
            literal: if s1.is_literal_origin() && s2.is_literal_origin() {
                Some(TStringLiteral::Unspecified)
            } else {
                None
            },
        }));
        *intersection_performed = true;
        return Some(combined);
    }

    if type_1.can_be_intersected() && type_2.can_be_intersected() {
        if let (TAtomic::Object(TObject::Named(n1)), TAtomic::Object(TObject::Named(n2))) = (type_1, type_2)
            && let (Some(c1), Some(c2)) =
                (codebase.get_class_like(n1.name.as_bytes()), codebase.get_class_like(n2.name.as_bytes()))
            && !c1.kind.is_interface()
            && !c1.kind.is_trait()
            && !c2.kind.is_interface()
            && !c2.kind.is_trait()
        {
            return None;
        }

        let mut result = type_1.clone();
        add_intersection_parts(&mut result, type_2);

        *intersection_performed = true;
        return Some(result);
    }

    None
}

/// Adds `other` and its intersected types to `result`, skipping any `result` already has.
fn add_intersection_parts(result: &mut TAtomic, other: &TAtomic) {
    let without_intersections = |atomic: &TAtomic| {
        let mut atomic = atomic.clone();
        match &mut atomic {
            TAtomic::Object(TObject::Named(named)) => named.intersection_types = None,
            TAtomic::GenericParameter(parameter) => parameter.intersection_types = None,
            TAtomic::Iterable(iterable) => iterable.intersection_types = None,
            TAtomic::Reference(TReference::Symbol { intersection_types, .. }) => *intersection_types = None,
            _ => {}
        }

        atomic
    };

    let main = without_intersections(result);
    for part in std::iter::once(without_intersections(other))
        .chain(other.get_intersection_types().into_iter().flatten().cloned())
    {
        if part != main && !result.get_intersection_types().is_some_and(|types| types.contains(&part)) {
            result.add_intersection_type(part);
        }
    }
}

#[must_use]
pub fn get_iterable_parameters(atomic: &TAtomic, codebase: &CodebaseMetadata) -> Option<(TUnion, TUnion)> {
    let (mut key, mut value) = get_iterable_parameters_impl(atomic, codebase, &[])?;
    if let TAtomic::Object(object @ TObject::Named(_)) = atomic {
        let has_static = |union: &TUnion| {
            union.types.iter().any(
                |atomic| matches!(atomic, TAtomic::Object(TObject::Named(named)) if named.is_static || named.is_this),
            )
        };

        if has_static(&key) || has_static(&value) {
            let options = TypeExpansionOptions {
                static_class_type: StaticClassType::Object(object.clone()),
                ..Default::default()
            };
            expander::expand_union(codebase, &mut key, &options);
            expander::expand_union(codebase, &mut value, &options);
        }
    }

    Some((key, value))
}

fn get_iterable_parameters_impl(
    atomic: &TAtomic,
    codebase: &CodebaseMetadata,
    visited_aggregates: &[Word],
) -> Option<(TUnion, TUnion)> {
    let mut parameters = get_primary_iterable_parameters(atomic, codebase, visited_aggregates);
    for intersection in atomic.get_intersection_types().unwrap_or_default() {
        let Some((key, value)) = get_iterable_parameters_impl(intersection, codebase, visited_aggregates) else {
            continue;
        };

        parameters = Some(match parameters {
            Some((primary_key, primary_value)) => (
                intersect_read_types(&primary_key, &key, codebase),
                intersect_read_types(&primary_value, &value, codebase),
            ),
            None => (key, value),
        });
    }

    parameters
}

fn get_primary_iterable_parameters(
    atomic: &TAtomic,
    codebase: &CodebaseMetadata,
    visited_aggregates: &[Word],
) -> Option<(TUnion, TUnion)> {
    if atomic.is_generator()
        && let Some(generator_parameters) = atomic.get_generator_parameters()
    {
        let mut key_type = generator_parameters.0;
        let mut value_type = generator_parameters.1;

        expander::expand_union(codebase, &mut key_type, &TypeExpansionOptions::default());
        expander::expand_union(codebase, &mut value_type, &TypeExpansionOptions::default());

        return Some((key_type, value_type));
    }

    'parameters: {
        match atomic {
            TAtomic::Iterable(iterable) => {
                let mut key_type = iterable.get_key_type().clone();
                let mut value_type = iterable.get_value_type().clone();

                expander::expand_union(codebase, &mut key_type, &TypeExpansionOptions::default());
                expander::expand_union(codebase, &mut value_type, &TypeExpansionOptions::default());

                Some((key_type, value_type))
            }
            TAtomic::Array(array_type) => {
                let (mut key_type, mut value_type) = get_array_parameters(array_type, codebase);

                expander::expand_union(codebase, &mut key_type, &TypeExpansionOptions::default());
                expander::expand_union(codebase, &mut value_type, &TypeExpansionOptions::default());

                Some((key_type, value_type))
            }
            TAtomic::Object(object) => {
                let name = object.get_name()?;
                let traversable = word("traversable");
                let iterator = word("iterator");
                let iterator_aggregate = word("iteratoraggregate");

                let class_metadata = codebase.get_class_like(name.as_bytes())?;
                let is_iterator_interface = class_metadata.name == iterator
                    || class_metadata.name == traversable
                    || class_metadata.name == iterator_aggregate;

                if !is_iterator_interface && !class_metadata.all_parent_interfaces.contains(&traversable) {
                    break 'parameters None;
                }

                let traversable_metadata = codebase.get_class_like(traversable.as_bytes())?;
                let key_template = traversable_metadata.template_types.get_index(0).map(|(name, _)| *name)?;
                let value_template = traversable_metadata.template_types.get_index(1).map(|(name, _)| *name)?;

                let mut key_type = get_specialized_template_type(
                    codebase,
                    key_template,
                    traversable,
                    class_metadata,
                    object.get_type_parameters(),
                )
                .unwrap_or_else(get_mixed);

                let mut value_type = get_specialized_template_type(
                    codebase,
                    value_template,
                    traversable,
                    class_metadata,
                    object.get_type_parameters(),
                )
                .unwrap_or_else(get_mixed);

                resolve_unbound_generic_parameters(
                    codebase,
                    class_metadata,
                    object.get_type_parameters(),
                    &mut key_type,
                );
                resolve_unbound_generic_parameters(
                    codebase,
                    class_metadata,
                    object.get_type_parameters(),
                    &mut value_type,
                );

                if is_iterator_interface {
                    return Some((key_type, value_type));
                }

                if class_metadata.all_parent_interfaces.contains(&iterator_aggregate) {
                    if !visited_aggregates.contains(&class_metadata.name)
                        && let Some(inner_iter) = get_iterator_method_return_type(
                            codebase,
                            class_metadata,
                            object.get_type_parameters(),
                            b"getiterator",
                        )
                    {
                        let mut next_visited = Vec::with_capacity(visited_aggregates.len() + 1);
                        next_visited.extend_from_slice(visited_aggregates);
                        next_visited.push(class_metadata.name);

                        if let Some((inner_k, inner_v)) = inner_iter.types.iter().try_fold(
                            (get_never(), get_never()),
                            |(key, value), atomic_inner| {
                                let (inner_key, inner_value) =
                                    get_iterable_parameters_impl(atomic_inner, codebase, &next_visited)?;

                                Some((
                                    add_union_type(key, &inner_key, codebase, combiner::CombinerOptions::default()),
                                    add_union_type(value, &inner_value, codebase, combiner::CombinerOptions::default()),
                                ))
                            },
                        ) {
                            key_type = prefer_iterator_method_type(codebase, key_type, inner_k);
                            value_type = prefer_iterator_method_type(codebase, value_type, inner_v);
                        }
                    }

                    return Some((key_type, value_type));
                }

                if !key_type.is_mixed() && !value_type.is_mixed() {
                    return Some((key_type, value_type));
                }

                if class_metadata.all_parent_interfaces.contains(&iterator) {
                    if key_type.is_mixed()
                        && let Some(method_key) = get_iterator_method_return_type(
                            codebase,
                            class_metadata,
                            object.get_type_parameters(),
                            b"key",
                        )
                        && !method_key.is_mixed()
                    {
                        key_type = method_key;
                    }

                    if value_type.is_mixed()
                        && let Some(method_val) = get_iterator_method_return_type(
                            codebase,
                            class_metadata,
                            object.get_type_parameters(),
                            b"current",
                        )
                        && !method_val.is_mixed()
                    {
                        value_type = method_val;
                    }
                }

                Some((key_type, value_type))
            }
            _ => None,
        }
    }
}

fn prefer_iterator_method_type(codebase: &CodebaseMetadata, declared: TUnion, method: TUnion) -> TUnion {
    if method.is_mixed() || (!declared.is_mixed() && union_comparator::is_contained(codebase, &declared, &method)) {
        declared
    } else {
        method
    }
}

#[must_use]
pub fn get_array_parameters(array_type: &TArray, codebase: &CodebaseMetadata) -> (TUnion, TUnion) {
    match array_type.specialize(None, codebase).as_ref() {
        TArray::Keyed(keyed_data) => {
            let mut key_types = vec![];
            let mut value_param;

            if let Some((key_param, value_p)) = &keyed_data.parameters {
                key_types.extend(key_param.types.iter().cloned());
                value_param = (**value_p).clone();
            } else {
                key_types.push(TAtomic::Never);
                value_param = get_never();
            }

            if let Some(known_items) = &keyed_data.known_items {
                for (key, (_, item_type)) in known_items.iter() {
                    key_types.push(key.to_atomic());
                    value_param =
                        add_union_type(value_param, item_type, codebase, combiner::CombinerOptions::default());
                }
            }

            if key_types.is_empty() {
                key_types.push(TAtomic::Never);
            }

            let combined_key_types = combiner::combine(key_types, codebase, combiner::CombinerOptions::default());
            let key_param_union = TUnion::from_vec(combined_key_types);

            value_param.set_unproven_item(false);

            (key_param_union, value_param)
        }
        TArray::List(list_data) => {
            let mut key_types = vec![];
            let mut value_type = (*list_data.element_type).clone();

            if let Some(known_elements) = &list_data.known_elements {
                for (key_idx, (_, element_type)) in known_elements.iter() {
                    key_types.push(TAtomic::Scalar(TScalar::literal_int(*key_idx as i64)));

                    value_type =
                        combine_union_types(element_type, &value_type, codebase, combiner::CombinerOptions::default());
                }
            }

            if key_types.is_empty() || !value_type.is_never() {
                if value_type.is_never() {
                    key_types.push(TAtomic::Never);
                } else {
                    key_types.push(TAtomic::Scalar(TScalar::Integer(TInteger::non_negative())));
                }
            }

            let key_type =
                TUnion::from_vec(combiner::combine(key_types, codebase, combiner::CombinerOptions::default()));

            value_type.set_unproven_item(false);

            (key_type, value_type)
        }
    }
}

#[must_use]
pub fn get_iterable_value_parameter(atomic: &TAtomic, codebase: &CodebaseMetadata) -> Option<TUnion> {
    if let TAtomic::Array(array) = atomic {
        return Some(get_array_value_parameter(array, codebase));
    }

    get_iterable_value_parameter_impl(atomic, codebase, &[])
}

fn get_iterable_value_parameter_impl(
    atomic: &TAtomic,
    codebase: &CodebaseMetadata,
    visited_aggregates: &[Word],
) -> Option<TUnion> {
    let mut value = get_primary_iterable_value_parameter(atomic, codebase, visited_aggregates);
    for intersection in atomic.get_intersection_types().unwrap_or_default() {
        let Some(intersection_value) = get_iterable_value_parameter_impl(intersection, codebase, visited_aggregates)
        else {
            continue;
        };

        value = Some(match value {
            Some(primary) => intersect_read_types(&primary, &intersection_value, codebase),
            None => intersection_value,
        });
    }

    value
}

fn get_primary_iterable_value_parameter(
    atomic: &TAtomic,
    codebase: &CodebaseMetadata,
    visited_aggregates: &[Word],
) -> Option<TUnion> {
    if atomic.is_generator()
        && let Some(generator_parameters) = atomic.get_generator_parameters()
    {
        return Some(generator_parameters.1);
    }

    match atomic {
        TAtomic::Iterable(iterable) => Some(iterable.get_value_type().clone()),
        TAtomic::Array(array_type) => Some(get_array_value_parameter(array_type, codebase)),
        TAtomic::Object(object) => {
            let name = object.get_name()?;
            let traversable = word("traversable");

            let class_metadata = codebase.get_class_like(name.as_bytes())?;
            if !codebase.is_instance_of(class_metadata.name.as_bytes(), traversable.as_bytes()) {
                return None;
            }

            let traversable_metadata = codebase.get_class_like(traversable.as_bytes())?;
            let value_template = traversable_metadata.template_types.get_index(1).map(|(name, _)| *name)?;

            let mut value = get_specialized_template_type(
                codebase,
                value_template,
                traversable,
                class_metadata,
                object.get_type_parameters(),
            )?;

            resolve_unbound_generic_parameters(codebase, class_metadata, object.get_type_parameters(), &mut value);
            if !value.is_mixed() {
                return Some(value);
            }

            if class_metadata.all_parent_interfaces.contains(&word("iterator")) {
                return get_iterator_method_return_type(
                    codebase,
                    class_metadata,
                    object.get_type_parameters(),
                    b"current",
                )
                .or(Some(value));
            }

            if class_metadata.all_parent_interfaces.contains(&word("iteratoraggregate"))
                && !visited_aggregates.contains(&class_metadata.name)
                && let Some(iterator) = get_iterator_method_return_type(
                    codebase,
                    class_metadata,
                    object.get_type_parameters(),
                    b"getiterator",
                )
            {
                let mut visited = Vec::with_capacity(visited_aggregates.len() + 1);
                visited.extend_from_slice(visited_aggregates);
                visited.push(class_metadata.name);

                return iterator
                    .types
                    .iter()
                    .try_fold(get_never(), |result, atomic| {
                        let inner = get_iterable_value_parameter_impl(atomic, codebase, &visited)?;

                        Some(add_union_type(result, &inner, codebase, combiner::CombinerOptions::default()))
                    })
                    .or(Some(value));
            }

            Some(value)
        }
        _ => None,
    }
}

#[must_use]
pub fn get_array_value_parameter(array_type: &TArray, codebase: &CodebaseMetadata) -> TUnion {
    match array_type.specialize(None, codebase).as_ref() {
        TArray::Keyed(keyed_data) => {
            let mut value_param;

            if let Some((_, value_p)) = &keyed_data.parameters {
                value_param = (**value_p).clone();
            } else {
                value_param = get_never();
            }

            if let Some(known_items) = &keyed_data.known_items {
                for (_, item_type) in known_items.values() {
                    value_param =
                        combine_union_types(item_type, &value_param, codebase, combiner::CombinerOptions::default());
                }
            }

            value_param.set_unproven_item(false);

            value_param
        }
        TArray::List(list_data) => {
            let mut value_param = (*list_data.element_type).clone();

            if let Some(known_elements) = &list_data.known_elements {
                for (_, element_type) in known_elements.values() {
                    value_param =
                        combine_union_types(element_type, &value_param, codebase, combiner::CombinerOptions::default());
                }
            }

            value_param.set_unproven_item(false);

            value_param
        }
    }
}

/// Resolves a generic template from an ancestor class in the context of a descendant class.
///
/// This function correctly traverses the pre-calculated inheritance map to determine the
/// concrete type of a template parameter.
#[must_use]
pub fn get_specialized_template_type(
    codebase: &CodebaseMetadata,
    template_name: Word,
    template_defining_class_id: Word,
    instantiated_class_metadata: &ClassLikeMetadata,
    instantiated_type_parameters: Option<&[TUnion]>,
) -> Option<TUnion> {
    let defining_class_metadata = codebase.get_class_like(template_defining_class_id.as_bytes())?;

    if defining_class_metadata.name == instantiated_class_metadata.name {
        let index = instantiated_class_metadata.get_template_index_for_name(template_name)?;

        let Some(instantiated_type_parameters) = instantiated_type_parameters else {
            let template = instantiated_class_metadata.get_template_type(template_name)?;
            let mut result = template.constraint.clone();
            resolve_unbound_generic_parameters(codebase, instantiated_class_metadata, None, &mut result);

            expander::expand_union(codebase, &mut result, &TypeExpansionOptions::default());

            return Some(result);
        };

        let mut result = instantiated_type_parameters.get(index).cloned()?;

        expander::expand_union(codebase, &mut result, &TypeExpansionOptions::default());

        return Some(result);
    }

    let template = defining_class_metadata.get_template_type(template_name)?;
    let template_union = wrap_atomic(TAtomic::GenericParameter(TGenericParameter {
        parameter_name: template_name,
        defining_entity: template.defining_entity,
        constraint: Arc::new(template.constraint.clone()),
        intersection_types: None,
    }));

    let mut template_result = TemplateResult::default();
    for (defining_class, template_parameters) in &instantiated_class_metadata.template_extended_parameters {
        for (parameter_name, parameter_type) in template_parameters {
            template_result.add_lower_bound(
                *parameter_name,
                GenericParent::ClassLike(*defining_class),
                parameter_type.clone(),
            );
        }
    }

    let mut template_type = inferred_type_replacer::replace(&template_union, &template_result, codebase);
    if let Some(type_parameters) = instantiated_type_parameters {
        let mut template_result = TemplateResult::default();
        for (i, parameter_type) in type_parameters.iter().enumerate() {
            if let Some(parameter_name) = instantiated_class_metadata.get_template_name_for_index(i) {
                template_result.add_lower_bound(
                    parameter_name,
                    GenericParent::ClassLike(instantiated_class_metadata.name),
                    parameter_type.clone(),
                );
            }
        }

        if !template_result.lower_bounds.is_empty() {
            template_type = inferred_type_replacer::replace(&template_type, &template_result, codebase);
        }
    }

    resolve_unbound_generic_parameters(
        codebase,
        instantiated_class_metadata,
        instantiated_type_parameters,
        &mut template_type,
    );

    expander::expand_union(
        codebase,
        &mut template_type,
        &TypeExpansionOptions {
            static_class_type: StaticClassType::Name(instantiated_class_metadata.original_name),
            ..Default::default()
        },
    );

    Some(template_type)
}

pub fn resolve_unbound_generic_parameters(
    codebase: &CodebaseMetadata,
    class_metadata: &ClassLikeMetadata,
    type_parameters: Option<&[TUnion]>,
    union: &mut TUnion,
) {
    if !union.has_template_types() {
        return;
    }

    let mut template_result = TemplateResult::default();
    for node in union.get_all_child_nodes() {
        if let TypeRef::Atomic(TAtomic::GenericParameter(parameter)) = node
            && is_unbound_class_template(class_metadata, type_parameters, parameter)
        {
            let mut bound = (*parameter.constraint).clone();
            resolve_unbound_generic_parameters(codebase, class_metadata, type_parameters, &mut bound);
            template_result.add_lower_bound(parameter.parameter_name, parameter.defining_entity, bound);
        }
    }

    if !template_result.lower_bounds.is_empty() {
        *union = inferred_type_replacer::replace(union, &template_result, codebase);
    }
}

fn is_unbound_class_template(
    class_metadata: &ClassLikeMetadata,
    type_parameters: Option<&[TUnion]>,
    parameter: &TGenericParameter,
) -> bool {
    let GenericParent::ClassLike(defining_class) = parameter.defining_entity else {
        return false;
    };

    if defining_class == class_metadata.name {
        return type_parameters.is_none_or(|type_parameters| {
            class_metadata
                .get_template_index_for_name(parameter.parameter_name)
                .is_none_or(|index| index >= type_parameters.len())
        });
    }

    (class_metadata.all_parent_classes.contains(&defining_class)
        || class_metadata.all_parent_interfaces.contains(&defining_class))
        && !class_metadata
            .template_extended_parameters
            .get(&defining_class)
            .is_some_and(|parameters| parameters.contains_key(&parameter.parameter_name))
}

/// Gets the specialized return type of an iterator protocol method.
#[must_use]
pub fn get_iterator_method_return_type(
    codebase: &CodebaseMetadata,
    class_metadata: &ClassLikeMetadata,
    type_parameters: Option<&[TUnion]>,
    method_name: &[u8],
) -> Option<TUnion> {
    let method = codebase.get_declaring_method(class_metadata.name.as_bytes(), method_name)?;
    let return_type_meta = method.return_type_metadata.as_ref()?;
    let mut return_type = return_type_meta.type_union.clone();

    if return_type.has_template_types() {
        let mut template_result = TemplateResult::default();
        for node in return_type.get_all_child_nodes() {
            if let TypeRef::Atomic(TAtomic::GenericParameter(parameter)) = node
                && let GenericParent::ClassLike(class_name) = parameter.defining_entity
                && let Some(template_type) = get_specialized_template_type(
                    codebase,
                    parameter.parameter_name,
                    class_name,
                    class_metadata,
                    type_parameters,
                )
            {
                template_result.add_lower_bound(parameter.parameter_name, parameter.defining_entity, template_type);
            }
        }

        if !template_result.lower_bounds.is_empty() {
            return_type = inferred_type_replacer::replace(&return_type, &template_result, codebase);
        }

        resolve_unbound_generic_parameters(codebase, class_metadata, type_parameters, &mut return_type);
    }

    let expansion_options = TypeExpansionOptions {
        self_class: Some(class_metadata.name),
        static_class_type: StaticClassType::Name(class_metadata.name),
        ..Default::default()
    };
    expander::expand_union(codebase, &mut return_type, &expansion_options);
    Some(return_type)
}

/// `~` flips every bit: an int range is mirrored, and a string keeps only its length and literal origin.
pub fn bitwise_not_atomics(atomics: &[TAtomic], results: &mut Vec<TAtomic>) {
    for atomic in atomics {
        match atomic {
            TAtomic::Scalar(TScalar::Integer(integer)) => {
                results.push(TAtomic::Scalar(TScalar::Integer(match integer.get_literal_value() {
                    Some(value) => TInteger::literal(!value),
                    None if integer.is_unspecified_literal() => TInteger::unspecified_literal(),
                    None => TInteger::from_bounds(
                        integer.get_maximum_value().map(|maximum| !maximum),
                        integer.get_minimum_value().map(|minimum| !minimum),
                    ),
                })))
            }
            TAtomic::Scalar(TScalar::Float(float)) => results.push(match float.get_literal_value() {
                Some(value) if value.is_finite() && value.abs() < 9.2e18 => {
                    TAtomic::Scalar(TScalar::literal_int(!(value as i64)))
                }
                _ => TAtomic::Scalar(TScalar::int()),
            }),
            TAtomic::Scalar(TScalar::String(string)) => {
                results.push(TAtomic::Scalar(TScalar::String(if string.is_literal_origin() {
                    TString::unspecified_literal(string.is_non_empty())
                } else {
                    TString::general_with_props(false, false, string.is_non_empty(), false, TStringCasing::Unspecified)
                })))
            }
            TAtomic::Scalar(TScalar::ClassLikeString(_)) => {
                results.push(TAtomic::Scalar(TScalar::non_empty_string()));
            }
            TAtomic::Scalar(TScalar::Numeric) => {
                results.push(TAtomic::Scalar(TScalar::int()));
                results.push(TAtomic::Scalar(TScalar::non_empty_string()));
            }
            TAtomic::Scalar(TScalar::ArrayKey) => {
                results.push(TAtomic::Scalar(TScalar::int()));
                results.push(TAtomic::Scalar(TScalar::string()));
            }
            TAtomic::GenericParameter(parameter) => bitwise_not_atomics(&parameter.constraint.types, results),
            other => results.push(other.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use mago_word::word;

    use crate::metadata::CodebaseMetadata;
    use crate::ttype::atomic::TAtomic;
    use crate::ttype::atomic::object::TObject;
    use crate::ttype::atomic::object::named::TNamedObject;
    use crate::ttype::combiner::CombinerOptions;
    use crate::ttype::flags::UnionFlags;
    use crate::ttype::union::TUnion;

    use super::add_optional_union_type;
    use super::add_optional_union_type_rc;
    use super::combine_owned_union_types_rc;
    use super::combine_union_types;
    use super::combine_union_types_rc;
    use super::get_empty_keyed_array;
    use super::get_int;
    use super::get_list;
    use super::get_mixed;
    use super::get_never;
    use super::get_string;
    use super::intersect_union_types;

    fn assert_exact(actual: &TUnion, expected: &TUnion) {
        assert_eq!(actual.types, expected.types);
        assert_eq!(actual.flags, expected.flags);
    }

    #[test]
    fn rc_merges_keep_the_first_equal_union_and_all_its_flags() {
        let codebase = CodebaseMetadata::new();
        let ignored_flags = [
            UnionFlags::empty(),
            UnionFlags::POPULATED,
            UnionFlags::NULLSAFE_NULL,
            UnionFlags::POPULATED.union(UnionFlags::NULLSAFE_NULL),
        ];
        for first_flags in ignored_flags {
            for second_flags in ignored_flags {
                let mut first = get_int();
                let shared_flags = UnionFlags::HAD_TEMPLATE
                    .union(UnionFlags::BY_REFERENCE)
                    .union(UnionFlags::REFERENCE_FREE)
                    .union(UnionFlags::POSSIBLY_UNDEFINED_FROM_TRY)
                    .union(UnionFlags::POSSIBLY_UNDEFINED)
                    .union(UnionFlags::IGNORE_NULLABLE_ISSUES)
                    .union(UnionFlags::IGNORE_FALSABLE_ISSUES)
                    .union(UnionFlags::FROM_TEMPLATE_DEFAULT)
                    .union(UnionFlags::FROM_UNSPECIFIED_TEMPLATE)
                    .union(UnionFlags::UNPROVEN_ITEM);
                first.flags = first_flags.union(shared_flags);
                let mut second = first.clone();
                second.flags = second_flags.union(shared_flags);
                let first = Rc::new(first);
                let second = Rc::new(second);
                assert!(!Rc::ptr_eq(&first, &second));
                assert_eq!(first, second);

                let expected = combine_union_types(&first, &second, &codebase, CombinerOptions::default());
                let actual = combine_union_types_rc(&first, &second, &codebase, CombinerOptions::default());
                assert_exact(&actual, &expected);
                assert!(Rc::ptr_eq(&actual, &first));

                let expected = add_optional_union_type((*first).clone(), Some(&second), &codebase);
                let actual = add_optional_union_type_rc(&first, Some(&second), &codebase);
                assert_exact(&actual, &expected);
                assert!(Rc::ptr_eq(&actual, &first));
            }
        }
    }

    #[test]
    fn combining_enum_cases_matches_the_combiner() {
        let codebase = CodebaseMetadata::new();
        let case = |name: &str| TAtomic::Object(TObject::new_enum_case(word("E"), word(name)));
        let first = TUnion::from_vec(vec![case("C"), case("A"), case("D")]);
        let second = TUnion::from_vec(vec![case("B"), case("C")]);
        let expected = TUnion::from_vec(super::combiner::combine(
            first.types.iter().chain(second.types.iter()).cloned().collect(),
            &codebase,
            CombinerOptions::default(),
        ));

        assert_exact(&combine_union_types(&first, &second, &codebase, CombinerOptions::default()), &expected);
        assert_exact(&combine_union_types(&second, &first, &codebase, CombinerOptions::default()), &expected);
    }

    #[test]
    fn repeated_intersection_with_the_same_object_does_not_grow() {
        let codebase = CodebaseMetadata::new();
        let array_access = TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(word("ArrayAccess")))));
        let mut narrowed = Some(array_access.clone());
        for _ in 0..3 {
            narrowed = narrowed.and_then(|narrowed| intersect_union_types(&narrowed, &array_access, &codebase));
        }

        assert_eq!(narrowed.map(|narrowed| narrowed.types), Some(array_access.types));
    }

    #[test]
    fn rc_merges_keep_identical_and_missing_optional_inputs() {
        let codebase = CodebaseMetadata::new();
        let first = Rc::new(get_int());
        assert!(Rc::ptr_eq(&combine_union_types_rc(&first, &first, &codebase, CombinerOptions::default()), &first));
        assert!(Rc::ptr_eq(&add_optional_union_type_rc(&first, Some(&first), &codebase), &first));
        assert!(Rc::ptr_eq(&add_optional_union_type_rc(&first, None, &codebase), &first));
    }

    #[test]
    fn rc_merges_match_owned_results_for_unequal_unions() {
        let codebase = CodebaseMetadata::new();
        let first = Rc::new(get_int());
        for flag in [
            UnionFlags::HAD_TEMPLATE,
            UnionFlags::BY_REFERENCE,
            UnionFlags::REFERENCE_FREE,
            UnionFlags::POSSIBLY_UNDEFINED_FROM_TRY,
            UnionFlags::POSSIBLY_UNDEFINED,
            UnionFlags::IGNORE_NULLABLE_ISSUES,
            UnionFlags::IGNORE_FALSABLE_ISSUES,
            UnionFlags::FROM_TEMPLATE_DEFAULT,
            UnionFlags::FROM_UNSPECIFIED_TEMPLATE,
            UnionFlags::UNPROVEN_ITEM,
        ] {
            for mut second in [get_int(), get_string()] {
                second.flags = flag.union(UnionFlags::POPULATED);
                let second = Rc::new(second);
                assert_ne!(first, second);
                assert_exact(
                    &combine_union_types_rc(&first, &second, &codebase, CombinerOptions::default()),
                    &combine_union_types(&first, &second, &codebase, CombinerOptions::default()),
                );
                assert_exact(
                    &add_optional_union_type_rc(&first, Some(&second), &codebase),
                    &add_optional_union_type((*first).clone(), Some(&second), &codebase),
                );
            }
        }
    }

    #[test]
    fn consuming_rc_merges_match_borrowed_types_flags_and_shared_snapshots() {
        let codebase = CodebaseMetadata::new();
        let types = [get_int(), get_string(), get_never(), get_mixed(), get_empty_keyed_array(), get_list(get_int())];
        let flags = [
            UnionFlags::empty(),
            UnionFlags::HAD_TEMPLATE,
            UnionFlags::BY_REFERENCE,
            UnionFlags::REFERENCE_FREE,
            UnionFlags::POSSIBLY_UNDEFINED_FROM_TRY,
            UnionFlags::POSSIBLY_UNDEFINED,
            UnionFlags::IGNORE_NULLABLE_ISSUES,
            UnionFlags::IGNORE_FALSABLE_ISSUES,
            UnionFlags::FROM_TEMPLATE_DEFAULT,
            UnionFlags::FROM_UNSPECIFIED_TEMPLATE,
            UnionFlags::POPULATED,
            UnionFlags::NULLSAFE_NULL,
        ];

        for first_type in &types {
            for second_type in &types {
                for first_flags in flags {
                    for second_flags in flags {
                        let mut first = first_type.clone();
                        first.flags = first_flags;
                        let mut second = second_type.clone();
                        second.flags = second_flags;
                        let second = Rc::new(second);
                        let expected = combine_union_types(&first, &second, &codebase, CombinerOptions::default());

                        let shared = Rc::new(first.clone());
                        let actual = combine_owned_union_types_rc(
                            Rc::clone(&shared),
                            &second,
                            &codebase,
                            CombinerOptions::default(),
                        );
                        assert_exact(&actual, &expected);
                        assert_exact(&shared, &first);

                        let unique = Rc::new(first);
                        let original_pointer = Rc::as_ptr(&unique);
                        let equal = unique == second;
                        let actual =
                            combine_owned_union_types_rc(unique, &second, &codebase, CombinerOptions::default());
                        assert_exact(&actual, &expected);
                        if equal {
                            assert!(std::ptr::eq(Rc::as_ptr(&actual), original_pointer));
                        }
                    }
                }
            }
        }
    }
}
