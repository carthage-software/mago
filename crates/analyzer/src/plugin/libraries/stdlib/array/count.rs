//! `count()` and `sizeof()` return type provider.
//!
//! The stub only tells an empty array from a non-empty one. For a list or keyed array whose
//! items are known, the count is the number of items: a literal when no item is optional and
//! nothing else can be added, otherwise a range.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::get_int_range;
use mago_codex::ttype::get_literal_int;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

/// PHP 8.0's `HT_MAX_SIZE` on 64-bit builds (8.1 halved it): no array holds more elements.
pub const MAXIMUM_ARRAY_SIZE: i64 = 1 << 31;

static META: ProviderMeta = ProviderMeta::new("php::array::count", "count", "Returns the known size of an array");

#[derive(Default)]
pub struct CountProvider;

impl Provider for CountProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for CountProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"count", b"sizeof"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        if let Some(mode) = invocation.get_argument(1, &[b"mode"])
            && context.get_expression_type(mode)?.get_single_literal_int_value() != Some(0)
        {
            return None;
        }

        let value = invocation.get_argument(0, &[b"value"])?;
        let value_type = context.get_expression_type(value)?;

        let mut minimum = usize::MAX;
        let mut maximum = Some(0);
        for atomic in value_type.types.iter() {
            let (atomic_minimum, atomic_maximum) = count_bounds(atomic)?;
            minimum = minimum.min(atomic_minimum);
            maximum = maximum.zip(atomic_maximum).map(|(maximum, atomic_maximum)| maximum.max(atomic_maximum));
        }

        let minimum = i64::try_from(minimum).ok()?;
        match maximum.map(i64::try_from) {
            Some(Ok(maximum)) if maximum == minimum => Some(get_literal_int(minimum)),
            Some(Ok(maximum)) => Some(get_int_range(Some(minimum), Some(maximum))),
            _ => Some(get_int_range(Some(minimum), context.settings().strict_arithmetic.then_some(MAXIMUM_ARRAY_SIZE))),
        }
    }
}

fn count_bounds(atomic: &TAtomic) -> Option<(usize, Option<usize>)> {
    Some(match atomic {
        TAtomic::Array(TArray::List(list)) => bounds(
            list.known_elements.iter().flat_map(|elements| elements.values().filter_map(possible_item)),
            list.non_empty,
            list.element_type.is_never(),
        ),
        TAtomic::Array(TArray::Keyed(keyed)) => bounds(
            keyed.known_items.iter().flat_map(|items| items.values().filter_map(possible_item)),
            keyed.non_empty,
            keyed.parameters.is_none(),
        ),
        _ => return None,
    })
}

fn possible_item((optional, value): &(bool, TUnion)) -> Option<bool> {
    (!*optional || !value.is_never()).then_some(*optional)
}

fn bounds(optional_items: impl Iterator<Item = bool>, non_empty: bool, sealed: bool) -> (usize, Option<usize>) {
    let (mut required, mut total) = (0, 0);
    for optional in optional_items {
        total += 1;
        if !optional {
            required += 1;
        }
    }

    let minimum = if non_empty { required.max(1) } else { required };

    (minimum, sealed.then_some(total.max(minimum)))
}
