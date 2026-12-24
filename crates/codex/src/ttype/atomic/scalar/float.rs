use ordered_float::OrderedFloat;

use mago_word::Word;
use mago_word::concat_word;
use mago_word::f64_word;
use mago_word::word;

use crate::ttype::TType;
use crate::ttype::atomic::scalar::int::TInteger;

/// Represents PHP float types.
///
/// `float` is made of `finite-float`, `positive-infinite-float` (`INF`), `negative-infinite-float` (`-INF`)
/// and `nan-float` (`NAN`). Finite values may also be known exactly (`12.3`) or come from a literal whose
/// value is unknown (`literal-float`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TFloat {
    /// General `float` type.
    Float,
    /// Any float but `INF`, `-INF` and `NAN` (`finite-float`).
    Finite,
    /// `INF` (`positive-infinite-float`).
    PositiveInfinite,
    /// `-INF` (`negative-infinite-float`).
    NegativeInfinite,
    /// `NAN` (`nan-float`).
    Nan,
    /// A literal float where the value is unknown (`literal-float`).
    UnspecifiedLiteral,
    /// A specific finite literal float (e.g., `12.3`).
    Literal(OrderedFloat<f64>),
}

impl TFloat {
    /// Creates a new `FloatScalar` from an optional float value.
    #[inline]
    #[must_use]
    pub fn new(value: Option<f64>) -> Self {
        value.map_or(Self::Float, Self::literal)
    }

    /// Creates an instance representing the general `float` type.
    #[inline]
    #[must_use]
    pub const fn general() -> Self {
        Self::Float
    }

    /// Creates an instance representing the `finite-float` type.
    #[inline]
    #[must_use]
    pub const fn finite() -> Self {
        Self::Finite
    }

    /// Creates an instance representing the `literal-float` type (unspecified literal).
    #[inline]
    #[must_use]
    pub const fn unspecified_literal() -> Self {
        Self::UnspecifiedLiteral
    }

    /// Creates the type of one float value: `INF`, `-INF` and `NAN` get their own types, any other value a literal.
    #[inline]
    #[must_use]
    pub fn literal(value: f64) -> Self {
        if value.is_nan() {
            Self::Nan
        } else if value == f64::INFINITY {
            Self::PositiveInfinite
        } else if value == f64::NEG_INFINITY {
            Self::NegativeInfinite
        } else {
            Self::Literal(OrderedFloat::from(value))
        }
    }

    /// Checks if this represents the general `float` type.
    #[inline]
    #[must_use]
    pub const fn is_general(&self) -> bool {
        matches!(self, Self::Float)
    }

    /// Checks if every value of this type is finite: `finite-float` or a literal.
    #[inline]
    #[must_use]
    pub const fn is_finite(&self) -> bool {
        matches!(self, Self::Finite | Self::Literal(_))
    }

    /// The float types left when the values of `removed` are taken out of this one, splitting `float` into
    /// `finite-float`, `INF`, `-INF` and `NAN` as needed (`float` without one finite value stays `float`).
    #[must_use]
    pub fn without(&self, removed: TFloat) -> Vec<TFloat> {
        if removed.contains(*self) {
            return vec![];
        }

        if matches!(self, Self::Float)
            && matches!(removed, Self::Finite | Self::PositiveInfinite | Self::NegativeInfinite | Self::Nan)
        {
            return [Self::Finite, Self::PositiveInfinite, Self::NegativeInfinite, Self::Nan]
                .into_iter()
                .filter(|part| !removed.contains(*part))
                .collect();
        }

        vec![*self]
    }

    /// The int PHP gives for this float as `(int)`, `intval()` or an array key: see [`php_float_to_int`].
    #[must_use]
    pub fn to_int(&self) -> TInteger {
        self.get_literal_value().map_or(TInteger::Unspecified, |value| TInteger::literal(php_float_to_int(value)))
    }

    /// Checks if this represents an unspecified literal (`literal-float`).
    #[inline]
    #[must_use]
    pub const fn is_unspecified_literal(&self) -> bool {
        matches!(self, Self::UnspecifiedLiteral)
    }

    /// Checks if this type holds exactly one float: a literal, `INF`, `-INF` or `NAN`.
    #[inline]
    #[must_use]
    pub const fn is_literal(&self) -> bool {
        matches!(self, Self::Literal(_) | Self::PositiveInfinite | Self::NegativeInfinite | Self::Nan)
    }

    /// Checks if this originates from any kind of literal (specific or unspecified).
    #[inline]
    #[must_use]
    pub const fn is_literal_origin(&self) -> bool {
        matches!(self, Self::Literal(_) | Self::UnspecifiedLiteral)
    }

    /// Returns the value of a type that holds one float: a literal, `INF`, `-INF` or `NAN`.
    #[inline]
    #[must_use]
    pub fn get_literal_value(&self) -> Option<f64> {
        match self {
            Self::Literal(v) => Some(v.into_inner()),
            Self::PositiveInfinite => Some(f64::INFINITY),
            Self::NegativeInfinite => Some(f64::NEG_INFINITY),
            Self::Nan => Some(f64::NAN),
            _ => None,
        }
    }

    /// Checks if this float type is contained by another float type.
    ///
    /// Type hierarchy: Literal(v) ⊂ `UnspecifiedLiteral` ⊂ Float, Literal(v) ⊂ Finite ⊂ Float, and
    /// `PositiveInfinite`, `NegativeInfinite`, `Nan` ⊂ Float
    #[inline]
    #[must_use]
    pub fn contains(&self, other: TFloat) -> bool {
        match (self, other) {
            (Self::Float, _) => true,
            (Self::Finite, other) => other.is_finite(),
            (Self::UnspecifiedLiteral, Self::UnspecifiedLiteral | Self::Literal(_)) => true,
            (Self::Literal(v1), Self::Literal(v2)) => *v1 == v2,
            (Self::PositiveInfinite, Self::PositiveInfinite)
            | (Self::NegativeInfinite, Self::NegativeInfinite)
            | (Self::Nan, Self::Nan) => true,
            _ => false,
        }
    }
}

impl Default for TFloat {
    /// Returns the default value, representing the general `float` type.
    fn default() -> Self {
        Self::general()
    }
}

impl From<f64> for TFloat {
    /// Creates a new `FloatScalar` from a float value.
    fn from(value: f64) -> Self {
        Self::literal(value)
    }
}

impl TType for TFloat {
    #[inline]
    fn get_id(&self) -> Word {
        match self {
            Self::Float => word("float"),
            Self::Finite => word("finite-float"),
            Self::PositiveInfinite => word("positive-infinite-float"),
            Self::NegativeInfinite => word("negative-infinite-float"),
            Self::Nan => word("nan-float"),
            Self::UnspecifiedLiteral => word("literal-float"),
            Self::Literal(value) => concat_word!(b"float(", f64_word(**value), b")"),
        }
    }
}

/// The int PHP 8.5 gives for a float: the fraction is dropped, a value past the int range wraps modulo 2^64, and
/// `INF`, `-INF` and `NAN` give `0` (the last two with a warning).
#[must_use]
pub fn php_float_to_int(value: f64) -> i64 {
    if !value.is_finite() {
        return 0;
    }

    let two_pow_63 = 2f64.powi(63);
    let two_pow_64 = 2f64.powi(64);
    let truncated = value.trunc();
    if (-two_pow_63..two_pow_63).contains(&truncated) {
        return truncated as i64;
    }

    let wrapped = truncated.rem_euclid(two_pow_64);

    (if wrapped >= two_pow_63 { wrapped - two_pow_64 } else { wrapped }) as i64
}
