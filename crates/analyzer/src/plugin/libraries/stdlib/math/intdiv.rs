//! `intdiv()` divide-by-zero detector.
//!
//! `intdiv($num, $divisor)` throws `DivisionByZeroError` at runtime when
//! `$divisor` is zero. Mago can detect this statically when the divisor's
//! type is a literal `0` or an integer range that includes only zero.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::get_never;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Argument;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;

use crate::code::IssueCode;
use crate::plugin::context::HookContext;
use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::hook::FunctionCallHook;
use crate::plugin::hook::HookResult;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

#[derive(Default)]
pub struct IntdivHook;

/// Types `intdiv()` of two bounded ints as the range between its corners.
///
/// Truncating division moves one way in each argument while the divisor keeps its sign. Under
/// `strict-arithmetic` an open bound is `PHP_INT_MIN` or `PHP_INT_MAX`.
#[derive(Default)]
pub struct IntdivProvider;

impl Provider for IntdivProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta =
            ProviderMeta::new("php::math::intdiv::range", "intdiv", "Returns the int range of an integer division");

        &META
    }
}

impl FunctionReturnTypeProvider for IntdivProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"intdiv")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        if context.get_expression_type(invocation.get_argument(1, &[b"num2"])?).is_some_and(is_definitely_zero) {
            return Some(get_never());
        }

        let strict = context.settings().strict_arithmetic;
        let bounds = |index: usize, name: &[u8]| {
            let integer = context.get_expression_type(invocation.get_argument(index, &[name])?)?.get_single_int()?;
            let (minimum, maximum) = integer.get_bounds();
            if strict {
                Some((minimum.unwrap_or(i64::MIN), maximum.unwrap_or(i64::MAX)))
            } else {
                Some((minimum?, maximum?))
            }
        };

        let (lowest, highest) = bounds(0, b"num1")?;
        let (smallest, largest) = bounds(1, b"num2")?;
        if smallest <= 0 && largest >= 0 {
            return None;
        }

        let corners = [(lowest, smallest), (lowest, largest), (highest, smallest), (highest, largest)]
            .map(|(dividend, divisor)| i128::from(dividend) / i128::from(divisor));
        // `intdiv(PHP_INT_MIN, -1)` throws instead of returning `PHP_INT_MAX + 1`.
        let minimum = corners.into_iter().min()? as i64;
        let maximum = corners.into_iter().max()?.min(i128::from(i64::MAX)) as i64;

        let integer = if strict {
            TInteger::from_bounds((minimum != i64::MIN).then_some(minimum), (maximum != i64::MAX).then_some(maximum))
        } else {
            TInteger::from_bounds(Some(minimum), Some(maximum))
        };

        Some(TUnion::from_atomic(TAtomic::Scalar(TScalar::Integer(integer))))
    }
}

impl Provider for IntdivHook {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta =
            ProviderMeta::new("php::math::intdiv", "intdiv", "Detects intdiv() calls with a statically zero divisor.");

        &META
    }
}

impl FunctionCallHook for IntdivHook {
    fn after_function_call(&self, call: &FunctionCall<'_>, context: &mut HookContext<'_, '_>) -> HookResult<()> {
        let Expression::Identifier(identifier) = call.function else {
            return Ok(());
        };

        if !identifier.value().eq_ignore_ascii_case(b"intdiv") {
            return Ok(());
        }

        let Some(divisor_expr) = lookup_divisor_argument(call) else {
            return Ok(());
        };

        let Some(divisor_type) = context.get_expression_type(divisor_expr) else {
            return Ok(());
        };

        if !is_definitely_zero(divisor_type) {
            return Ok(());
        }

        context.report(
            IssueCode::InvalidOperand,
            Issue::error("Call to `intdiv()` with a zero divisor.")
                .with_annotation(Annotation::primary(divisor_expr.span()).with_message("This divisor is zero"))
                .with_annotation(Annotation::secondary(call.function.span()).with_message("In this `intdiv()` call"))
                .with_note("`intdiv($num, 0)` throws `DivisionByZeroError` at runtime.")
                .with_help("Guard the call with `$divisor !== 0` or restrict the divisor's type to exclude zero."),
        );

        Ok(())
    }
}

fn lookup_divisor_argument<'arena>(call: &FunctionCall<'arena>) -> Option<&'arena Expression<'arena>> {
    let mut seen_positional = 0;
    for argument in call.argument_list.arguments.iter() {
        match argument {
            Argument::Positional(arg) => {
                seen_positional += 1;
                if seen_positional == 2 {
                    return Some(arg.value);
                }
            }
            Argument::Named(arg) if arg.name.value == b"divisor" => {
                return Some(arg.value);
            }
            Argument::Named(_) => {}
        }
    }

    None
}

fn is_definitely_zero(ty: &TUnion) -> bool {
    if ty.types.is_empty() {
        return false;
    }

    ty.types.iter().all(|atomic| match atomic {
        TAtomic::Scalar(TScalar::Integer(integer)) => integer.is_zero(),
        _ => false,
    })
}
