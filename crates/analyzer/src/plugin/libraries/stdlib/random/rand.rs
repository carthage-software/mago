//! `rand()` and `mt_rand()` return type provider.

use mago_codex::ttype::get_int_range;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::random::rand", "rand/mt_rand", "Returns int range based on min/max arguments");

static TARGETS: [&[u8]; 2] = [b"rand", b"mt_rand"];

/// Provider for the `rand()` and `mt_rand()` functions.
///
/// Returns an int range based on the min/max arguments.
#[derive(Default)]
pub struct RandProvider;

impl Provider for RandProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for RandProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&TARGETS)
    }

    fn get_return_type(&self, ctx: &ProviderContext<'_, '_, '_>, call: &InvocationInfo<'_, '_, '_>) -> Option<TUnion> {
        // With no bounds both shift a 32-bit Mersenne Twister output right by one.
        if call.has_no_arguments() {
            return Some(get_int_range(Some(0), Some(i64::from(i32::MAX))));
        }

        let (min_lowest, min_highest) = int_bounds(ctx.get_expression_type(call.get_argument(0, &[b"min"])?)?)?;
        let (max_lowest, max_highest) = int_bounds(ctx.get_expression_type(call.get_argument(1, &[b"max"])?)?)?;

        // `rand()` swaps bounds given in the wrong order; `mt_rand()` throws.
        if call.function_name().eq_ignore_ascii_case("rand") {
            let lowest = min_lowest.zip(max_lowest).map(|(min, max)| min.min(max));
            let highest = min_highest.zip(max_highest).map(|(min, max)| min.max(max));

            return Some(get_int_range(lowest, highest));
        }

        if let (Some(min_lowest), Some(max_highest)) = (min_lowest, max_highest)
            && max_highest < min_lowest
        {
            return None;
        }

        Some(get_int_range(min_lowest, max_highest))
    }
}

/// The lowest and highest values of an int union, `None` for an open end; `None` if it holds anything but ints.
pub(super) fn int_bounds(union: &TUnion) -> Option<(Option<i64>, Option<i64>)> {
    if union.types.is_empty() || union.types.iter().any(|atomic| atomic.get_integer().is_none()) {
        return None;
    }

    Some((union.get_minimum_int_value(), union.get_maximum_int_value()))
}
