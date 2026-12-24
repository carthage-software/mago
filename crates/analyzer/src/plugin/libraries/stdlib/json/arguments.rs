//! `json_decode()` and `json_validate()` argument checks.

use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Argument;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;

use crate::code::IssueCode;
use crate::plugin::context::HookContext;
use crate::plugin::hook::FunctionCallHook;
use crate::plugin::hook::HookResult;
use crate::plugin::libraries::stdlib::json::json_encode::JSON_INVALID_UTF8_IGNORE;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;

/// Reports a `$depth` or `$flags` argument of `json_decode()` or `json_validate()` that always throws a `ValueError`.
///
/// PHP returns before it checks `$depth` when `$json` is empty, so the depth is reported only for a non-empty `$json`.
#[derive(Default)]
pub struct JsonArgumentHook;

impl Provider for JsonArgumentHook {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta = ProviderMeta::new(
            "php::json::arguments",
            "json_decode and json_validate arguments",
            "Detects json_decode() and json_validate() calls whose depth or flags always throw a ValueError.",
        );

        &META
    }
}

impl FunctionCallHook for JsonArgumentHook {
    fn after_function_call(&self, call: &FunctionCall<'_>, context: &mut HookContext<'_, '_>) -> HookResult<()> {
        let Some(name) = context.resolved_function() else {
            return Ok(());
        };

        let (function, depth_index, flags_index) = match name.to_ascii_lowercase().as_bytes() {
            b"json_decode" => ("json_decode", 2, None),
            b"json_validate" => ("json_validate", 1, Some(2)),
            _ => return Ok(()),
        };

        if let Some(flags_index) = flags_index
            && let Some(flags) = get_argument(call, flags_index, b"flags")
            && let Some(flags_type) = context.get_expression_type(flags)
            && lies_outside(flags_type, 0, 0)
            && lies_outside(flags_type, JSON_INVALID_UTF8_IGNORE, JSON_INVALID_UTF8_IGNORE)
        {
            context.report(
                IssueCode::InvalidArgument,
                Issue::error(format!(
                    "Argument #{} (`$flags`) of `{function}()` must be `0` or `JSON_INVALID_UTF8_IGNORE`.",
                    flags_index + 1
                ))
                .with_annotation(
                    Annotation::primary(flags.span())
                        .with_message(format!("These flags have type `{}`", flags_type.get_id())),
                )
                .with_annotation(
                    Annotation::secondary(call.function.span()).with_message(format!("In this `{function}()` call")),
                )
                .with_note(format!("`{function}()` throws a `ValueError` for any other flags."))
                .with_help("Pass `0` or `JSON_INVALID_UTF8_IGNORE`."),
            );
        }

        if get_argument(call, 0, b"json")
            .and_then(|json| context.get_expression_type(json))
            .is_some_and(TUnion::is_non_empty_string)
            && let Some(depth) = get_argument(call, depth_index, b"depth")
            && let Some(depth_type) = context.get_expression_type(depth)
            && lies_outside(depth_type, 1, i64::from(i32::MAX))
        {
            context.report(
                IssueCode::InvalidArgument,
                Issue::error(format!(
                    "Argument #{} (`$depth`) of `{function}()` must be between 1 and 2147483647.",
                    depth_index + 1
                ))
                .with_annotation(
                    Annotation::primary(depth.span())
                        .with_message(format!("This depth has type `{}`", depth_type.get_id())),
                )
                .with_annotation(
                    Annotation::secondary(call.function.span()).with_message(format!("In this `{function}()` call")),
                )
                .with_note(format!(
                    "`{function}()` throws a `ValueError` for a depth outside this range when `$json` is not empty."
                ))
                .with_help("Pass a depth between 1 and 2147483647."),
            );
        }

        Ok(())
    }
}

/// Whether every value of the type is an integer outside `minimum..=maximum`.
pub(super) fn lies_outside(value_type: &TUnion, minimum: i64, maximum: i64) -> bool {
    !value_type.types.is_empty()
        && value_type.types.iter().all(|atomic| match atomic {
            TAtomic::Scalar(TScalar::Integer(integer)) => {
                let (lowest, highest) = integer.get_bounds();
                lowest.is_some_and(|lowest| lowest > maximum) || highest.is_some_and(|highest| highest < minimum)
            }
            _ => false,
        })
}

fn get_argument<'arena>(call: &FunctionCall<'arena>, index: usize, name: &[u8]) -> Option<&'arena Expression<'arena>> {
    for (position, argument) in call.argument_list.arguments.iter().enumerate() {
        match argument {
            Argument::Positional(argument) if position == index => return Some(argument.value),
            Argument::Named(argument) if argument.name.value == name => return Some(argument.value),
            _ => {}
        }
    }

    None
}
