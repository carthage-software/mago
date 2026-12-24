//! `random_int()` return type provider.

use mago_codex::ttype::get_int_range;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::libraries::stdlib::random::rand::int_bounds;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::random::random_int", "random_int", "Returns int range based on min/max arguments");

/// Provider for the `random_int()` function.
///
/// Returns an int range based on the min/max arguments.
#[derive(Default)]
pub struct RandomIntProvider;

impl Provider for RandomIntProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for RandomIntProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"random_int")
    }

    fn get_return_type(&self, ctx: &ProviderContext<'_, '_, '_>, call: &InvocationInfo<'_, '_, '_>) -> Option<TUnion> {
        let (min_lowest, _) = int_bounds(ctx.get_expression_type(call.get_argument(0, &[b"min"])?)?)?;
        let (_, max_highest) = int_bounds(ctx.get_expression_type(call.get_argument(1, &[b"max"])?)?)?;

        // A maximum below the minimum throws.
        if let (Some(min_lowest), Some(max_highest)) = (min_lowest, max_highest)
            && max_highest < min_lowest
        {
            return None;
        }

        Some(get_int_range(min_lowest, max_highest))
    }
}
