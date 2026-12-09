//! `floatval()`, `intval()` and `boolval()` return type providers: the type the matching cast gives.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::combiner;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::get_bool;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_true;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;
use crate::utils::php_emulation::string_to_float;
use crate::utils::php_emulation::string_to_int;

#[derive(Default)]
pub struct FloatvalProvider;

#[derive(Default)]
pub struct IntvalProvider;

#[derive(Default)]
pub struct BoolvalProvider;

impl Provider for FloatvalProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta =
            ProviderMeta::new("php::variable::floatval", "floatval", "Returns the float a `(float)` cast gives");

        &META
    }
}

impl Provider for IntvalProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta =
            ProviderMeta::new("php::variable::intval", "intval", "Returns the int an `(int)` cast gives");

        &META
    }
}

impl Provider for BoolvalProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta =
            ProviderMeta::new("php::variable::boolval", "boolval", "Returns the bool a `(bool)` cast gives");

        &META
    }
}

impl FunctionReturnTypeProvider for FloatvalProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"floatval", b"doubleval"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let value_type = context.get_expression_type(invocation.get_argument(0, &[b"value"])?)?;

        let mut floats = Vec::with_capacity(value_type.types.len());
        for atomic in value_type.types.iter() {
            match atomic {
                TAtomic::Null => floats.push(TFloat::literal(0.0)),
                TAtomic::Scalar(TScalar::Bool(boolean)) => match boolean.value {
                    Some(value) => floats.push(TFloat::literal(f64::from(u8::from(value)))),
                    None => floats.extend([TFloat::literal(0.0), TFloat::literal(1.0)]),
                },
                TAtomic::Scalar(TScalar::Integer(integer)) => {
                    floats.push(
                        integer.get_literal_value().map_or(TFloat::Finite, |value| TFloat::literal(value as f64)),
                    );
                }
                TAtomic::Scalar(TScalar::Float(float)) => floats.push(*float),
                TAtomic::Scalar(TScalar::String(string)) => floats.push(match &string.literal {
                    Some(TStringLiteral::Value(value)) => {
                        TFloat::literal(string_to_float(value.as_bytes()).unwrap_or(0.0))
                    }
                    // A numeric string such as `1e999` gives `INF`.
                    _ => TFloat::Float,
                }),
                _ => return None,
            }
        }

        let atomics = floats.into_iter().map(|float| TAtomic::Scalar(TScalar::Float(float))).collect();
        Some(TUnion::from_vec(combiner::combine(atomics, context.codebase(), CombinerOptions::default())))
    }
}

impl FunctionReturnTypeProvider for IntvalProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"intval")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        // Another base reads strings differently from the cast.
        if let Some(base) = invocation.get_argument(1, &[b"base"])
            && context.get_expression_type(base)?.get_single_literal_int_value() != Some(10)
        {
            return None;
        }

        let value_type = context.get_expression_type(invocation.get_argument(0, &[b"value"])?)?;

        let mut integers = Vec::with_capacity(value_type.types.len());
        for atomic in value_type.types.iter() {
            match atomic {
                TAtomic::Null => integers.push(TInteger::literal(0)),
                TAtomic::Scalar(TScalar::Bool(boolean)) => match boolean.value {
                    Some(value) => integers.push(TInteger::literal(i64::from(value))),
                    None => integers.extend([TInteger::literal(0), TInteger::literal(1)]),
                },
                TAtomic::Scalar(TScalar::Integer(integer)) => integers.push(*integer),
                TAtomic::Scalar(TScalar::Float(float)) => integers.push(float.to_int()),
                TAtomic::Scalar(TScalar::String(string)) => integers.push(match &string.literal {
                    Some(TStringLiteral::Value(value)) => TInteger::literal(string_to_int(value.as_bytes())),
                    _ => TInteger::Unspecified,
                }),
                _ => return None,
            }
        }

        let atomics = integers.into_iter().map(|integer| TAtomic::Scalar(TScalar::Integer(integer))).collect();
        Some(TUnion::from_vec(combiner::combine(atomics, context.codebase(), CombinerOptions::default())))
    }
}

impl FunctionReturnTypeProvider for BoolvalProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"boolval")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let value_type = context.get_expression_type(invocation.get_argument(0, &[b"value"])?)?;
        if value_type.types.is_empty() {
            return None;
        }

        Some(if value_type.types.iter().all(TAtomic::is_truthy) {
            get_true()
        } else if value_type.types.iter().all(TAtomic::is_falsy) {
            get_false()
        } else {
            get_bool()
        })
    }
}
