//! `array_sum()` and `array_product()` of ints under `strict-arithmetic`: a float when the ints may leave the int
//! range.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::get_array_value_parameter;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::libraries::stdlib::array::count::MAXIMUM_ARRAY_SIZE;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

#[derive(Default)]
pub struct ArraySumProvider;

#[derive(Default)]
pub struct ArrayProductProvider;

impl Provider for ArraySumProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta = ProviderMeta::new(
            "php::array::array_sum",
            "array_sum",
            "Adds the overflow float to a sum of ints under strict-arithmetic",
        );

        &META
    }
}

impl Provider for ArrayProductProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta = ProviderMeta::new(
            "php::array::array_product",
            "array_product",
            "Adds the overflow float to a product of ints under strict-arithmetic",
        );

        &META
    }
}

impl FunctionReturnTypeProvider for ArraySumProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_sum")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let (lowest, highest) = int_element_bounds(context, invocation)?;
        let size = i128::from(MAXIMUM_ARRAY_SIZE);
        let fits = |sum: i128| i64::try_from(sum).is_ok();

        Some(if fits(size * lowest) && fits(size * highest) {
            TUnion::from_atomic(TAtomic::Scalar(TScalar::int()))
        } else {
            TUnion::from_vec(vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::finite_float())])
        })
    }
}

impl FunctionReturnTypeProvider for ArrayProductProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_product")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let (lowest, highest) = int_element_bounds(context, invocation)?;

        // Factors of size one at most never grow; any larger factor can repeat until `INF`.
        (lowest < -1 || highest > 1)
            .then(|| TUnion::from_vec(vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::float())]))
    }
}

/// The smallest and largest element of an array of ints, bools and nulls under `strict-arithmetic`, counting
/// `0` for the empty array.
fn int_element_bounds(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
) -> Option<(i128, i128)> {
    if !context.settings().strict_arithmetic {
        return None;
    }

    let array_type = context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?;
    let (mut lowest, mut highest) = (0, 0);
    for atomic in array_type.types.iter() {
        let TAtomic::Array(array) = atomic else {
            return None;
        };

        for element in get_array_value_parameter(array, context.codebase()).types.iter() {
            let (low, high) = match element {
                TAtomic::Scalar(TScalar::Integer(integer)) => {
                    let (low, high) = integer.get_bounds();
                    (low.unwrap_or(i64::MIN), high.unwrap_or(i64::MAX))
                }
                TAtomic::Scalar(TScalar::Bool(_)) => (0, 1),
                TAtomic::Null | TAtomic::Never => (0, 0),
                _ => return None,
            };

            lowest = lowest.min(i128::from(low));
            highest = highest.max(i128::from(high));
        }
    }

    Some((lowest, highest))
}
