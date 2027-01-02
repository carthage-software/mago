mod abs;
mod clamp;
mod intdiv;
mod max;
mod min;
mod pow;
mod rounding;

pub use abs::AbsProvider;
pub use clamp::ClampProvider;
pub use intdiv::IntdivHook;
pub use intdiv::IntdivProvider;
pub use max::MaxProvider;
pub use min::MinProvider;
pub use pow::PowProvider;
pub use rounding::RoundingProvider;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::is_certain_item;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::union::TUnion;

/// The arrays a value may be, reading a template through its constraint; `None` if it may be anything else.
fn collect_arrays(ty: &TUnion) -> Option<Vec<&TArray>> {
    let mut arrays = vec![];
    for atomic in ty.types.iter() {
        match atomic {
            TAtomic::Array(array) => arrays.push(array),
            TAtomic::GenericParameter(parameter) => arrays.extend(collect_arrays(&parameter.constraint)?),
            _ => return None,
        }
    }

    Some(arrays)
}

/// Extract a `TInteger` from a union type by computing the combined bounds of all integer atomics.
/// Returns `None` if any atomic in the union is not an integer.
#[allow(clippy::similar_names)]
fn get_integer_from_type(ty: &TUnion) -> Option<TInteger> {
    let mut result_lb: Option<Option<i64>> = None;
    let mut result_ub: Option<Option<i64>> = None;

    for atomic in ty.types.iter() {
        let TAtomic::Scalar(TScalar::Integer(integer)) = atomic else {
            return None;
        };

        let (lb, ub) = integer.get_bounds();

        result_lb = Some(match result_lb {
            None => lb,
            Some(prev) => match (prev, lb) {
                (Some(a), Some(b)) => Some(std::cmp::min(a, b)),
                _ => None,
            },
        });

        result_ub = Some(match result_ub {
            None => ub,
            Some(prev) => match (prev, ub) {
                (Some(a), Some(b)) => Some(std::cmp::max(a, b)),
                _ => None,
            },
        });
    }

    Some(TInteger::from_bounds(result_lb?, result_ub?))
}

/// Collect all integer atomics from a union type. Returns `None` if any atomic is not an integer.
fn collect_integers(ty: &TUnion) -> Option<Vec<TInteger>> {
    let mut integers = Vec::new();
    for atomic in ty.types.iter() {
        match atomic {
            TAtomic::Scalar(TScalar::Integer(integer)) => integers.push(*integer),
            _ => return None,
        }
    }

    Some(integers)
}

/// The integer type of each element of an array whose elements are all known and present: `min()` and `max()` pick
/// one of them.
fn get_known_element_integers(ty: &TUnion) -> Option<Vec<TInteger>> {
    let [TAtomic::Array(array)] = ty.types.as_ref() else {
        return None;
    };

    let elements: Vec<&TUnion> = match array {
        TArray::List(list) if list.element_type.is_never() => list
            .known_elements
            .as_deref()?
            .values()
            .map(|element| is_certain_item(element).then_some(&element.1))
            .collect::<Option<_>>()?,
        TArray::Keyed(keyed) if keyed.parameters.is_none() => keyed
            .known_items
            .as_deref()?
            .values()
            .map(|item| is_certain_item(item).then_some(&item.1))
            .collect::<Option<_>>()?,
        _ => return None,
    };

    if elements.is_empty() {
        return None;
    }

    elements.into_iter().map(get_integer_from_type).collect()
}
