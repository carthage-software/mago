//! `array_sum()` of a literal array folds to its sum. `array_sum()` and `array_product()` of ints under
//! `strict-arithmetic`: a float when the ints may leave the int range.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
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
            "Folds literal sums and adds the overflow float to a sum of ints under strict-arithmetic",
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
        if let Some(sum) =
            context.get_expression_type(invocation.get_argument(0, &[b"array"])?).and_then(constant_int_sum)
        {
            return Some(TUnion::from_atomic(TAtomic::Scalar(TScalar::literal_int(sum))));
        }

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

fn constant_int_sum(array_type: &TUnion) -> Option<i64> {
    let [TAtomic::Array(array)] = array_type.types.as_ref() else {
        return None;
    };

    let add = |sum: i64, (optional, value): &(bool, TUnion)| {
        if *optional {
            return None;
        }

        let addend = match value.types.as_ref() {
            [TAtomic::Scalar(TScalar::Integer(integer))] => integer.get_literal_value()?,
            [TAtomic::Scalar(TScalar::Bool(boolean))] if boolean.is_true() => 1,
            [TAtomic::Scalar(TScalar::Bool(boolean))] if boolean.is_false() => 0,
            [TAtomic::Null] => 0,
            _ => return None,
        };

        sum.checked_add(addend)
    };

    match array {
        _ if array.is_empty() => Some(0),
        TArray::List(list) if list.element_type.is_never() => list.known_elements.as_ref()?.values().try_fold(0, add),
        TArray::Keyed(keyed) if keyed.parameters.is_none() => keyed.known_items.as_ref()?.values().try_fold(0, add),
        _ => None,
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
