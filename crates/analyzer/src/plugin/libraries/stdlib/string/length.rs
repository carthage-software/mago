//! Bounds for string lengths and positions under `strict-arithmetic`.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::get_int_range;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

/// A string, its 24-byte header and its NUL byte, rounded up to 8 bytes, fit in one allocation, and no 64-bit
/// system maps more than `PHP_INT_MAX` bytes.
pub const MAXIMUM_STRING_LENGTH: i64 = i64::MAX - 32;

static LENGTH_META: ProviderMeta = ProviderMeta::new(
    "php::string::length",
    "mb_strlen/strspn/substr_count/...",
    "Bounds string lengths by the largest possible string under strict-arithmetic",
);

static POSITION_META: ProviderMeta = ProviderMeta::new(
    "php::string::position",
    "strpos/strrpos/mb_strpos/...",
    "Bounds string positions by the largest possible string under strict-arithmetic",
);

#[derive(Default)]
pub struct StringLengthProvider;

#[derive(Default)]
pub struct StringPositionProvider;

impl Provider for StringLengthProvider {
    fn meta() -> &'static ProviderMeta {
        &LENGTH_META
    }
}

impl Provider for StringPositionProvider {
    fn meta() -> &'static ProviderMeta {
        &POSITION_META
    }
}

impl FunctionReturnTypeProvider for StringLengthProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"mb_strlen", b"strspn", b"strcspn", b"substr_count", b"mb_substr_count"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        _invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        context.settings().strict_arithmetic.then(|| get_int_range(Some(0), Some(MAXIMUM_STRING_LENGTH)))
    }
}

impl FunctionReturnTypeProvider for StringPositionProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[
            b"strpos",
            b"stripos",
            b"strrpos",
            b"strripos",
            b"mb_strpos",
            b"mb_stripos",
            b"mb_strrpos",
            b"mb_strripos",
        ])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        _invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        context.settings().strict_arithmetic.then(|| {
            TUnion::from_vec(vec![
                TAtomic::Scalar(TScalar::Integer(TInteger::Range(0, MAXIMUM_STRING_LENGTH - 1))),
                TAtomic::Scalar(TScalar::r#false()),
            ])
        })
    }
}
