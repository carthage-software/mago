use mago_span::Span;

use crate::cst::cst::expression::Expression;
use crate::cst::cst::keyword::Keyword;
use crate::cst::sequence::TokenSeparatedSequence;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ArrayAccess<'arena> {
    pub array: &'arena Expression<'arena>,
    pub left_bracket: Span,
    pub index: &'arena Expression<'arena>,
    pub right_bracket: Span,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ArrayAppend<'arena> {
    pub array: &'arena Expression<'arena>,
    pub left_bracket: Span,
    pub right_bracket: Span,
}

/// Represents a PHP list, defined using `list` keyword and parentheses `()`.
///
/// # Example:
///
/// ```php
/// <?php
///
/// list($a, 'b' => $c, /* missing */, ...$rest) = $arr;
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct List<'arena> {
    pub list: Keyword<'arena>,
    pub left_parenthesis: Span,
    pub elements: TokenSeparatedSequence<'arena, ArrayElement<'arena>>,
    pub right_parenthesis: Span,
}

/// Represents a standard PHP array, defined using square brackets `[]`.
///
/// # Example:
///
/// ```php
/// <?php
///
/// $arr = ['apple', 'banana', 3 => 'orange'];
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Array<'arena> {
    pub left_bracket: Span,
    pub elements: TokenSeparatedSequence<'arena, ArrayElement<'arena>>,
    pub right_bracket: Span,
}

/// Represents a legacy PHP array, defined using `array` keyword and parentheses `()`.
///
/// # Example:
///
/// ```php
/// <?php
///
/// $arr = array('apple', 'banana', 3 => 'orange');
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LegacyArray<'arena> {
    pub array: Keyword<'arena>,
    pub left_parenthesis: Span,
    pub elements: TokenSeparatedSequence<'arena, ArrayElement<'arena>>,
    pub right_parenthesis: Span,
}

/// Represents an array element.
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum ArrayElement<'arena> {
    KeyValue(KeyValueArrayElement<'arena>),
    Value(ValueArrayElement<'arena>),
    Variadic(VariadicArrayElement<'arena>),
    Missing(MissingArrayElement),
}

/// Represents a key-value pair in an array.
///
/// # Example:
///
/// ```php
/// <?php
///
/// $arr = [
///   1 => 'orange',
/// ];
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct KeyValueArrayElement<'arena> {
    pub key: &'arena Expression<'arena>,
    pub double_arrow: Span,
    pub value: &'arena Expression<'arena>,
}

/// Represents a value in an array.
///
/// # Example:
///
/// ```php
/// <?php
///
/// $arr = [
///   'orange',
/// ];
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ValueArrayElement<'arena> {
    pub value: &'arena Expression<'arena>,
}

/// Represents a variadic array element.
///
/// # Example:
///
/// ```php
/// <?php
///
/// $arr = [
///   ...$other,
/// ];
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct VariadicArrayElement<'arena> {
    pub ellipsis: Span,
    pub value: &'arena Expression<'arena>,
}

/// Represents a missing array element.
///
/// # Example:
///
/// ```php
/// <?php
///
/// $arr = [
///   'first',
///   ,
///   'third',
/// ];
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MissingArrayElement {
    pub comma: Span,
}

impl<'arena> ArrayElement<'arena> {
    #[inline]
    #[must_use]
    pub const fn is_variadic(&self) -> bool {
        matches!(self, ArrayElement::Variadic(_))
    }

    #[inline]
    #[must_use]
    pub const fn is_missing(&self) -> bool {
        matches!(self, ArrayElement::Missing(_))
    }

    #[inline]
    #[must_use]
    pub const fn is_key_value(&self) -> bool {
        matches!(self, ArrayElement::KeyValue(_))
    }

    #[inline]
    #[must_use]
    pub const fn is_value(&self) -> bool {
        matches!(self, ArrayElement::Value(_))
    }

    #[inline]
    #[must_use]
    pub fn get_key(&self) -> Option<&Expression<'arena>> {
        match self {
            ArrayElement::KeyValue(element) => Some(element.key),
            ArrayElement::Value(_) => None,
            ArrayElement::Variadic(_) => None,
            ArrayElement::Missing(_) => None,
        }
    }

    #[inline]
    #[must_use]
    pub fn get_value(&self) -> Option<&Expression<'arena>> {
        match self {
            ArrayElement::KeyValue(element) => Some(element.value),
            ArrayElement::Value(element) => Some(element.value),
            ArrayElement::Variadic(element) => Some(element.value),
            ArrayElement::Missing(_) => None,
        }
    }
}

mago_span::span_of_fields!(ArrayAccess<'_>, array, right_bracket);

mago_span::span_of_fields!(ArrayAppend<'_>, array, right_bracket);

mago_span::span_of_fields!(List<'_>, list, right_parenthesis);

mago_span::span_of_fields!(Array<'_>, left_bracket, right_bracket);

mago_span::span_of_fields!(LegacyArray<'_>, array, right_parenthesis);

mago_span::span_of_variants!(ArrayElement<'_>, KeyValue, Value, Variadic, Missing);

mago_span::span_of_fields!(KeyValueArrayElement<'_>, key, value);

mago_span::span_of_fields!(ValueArrayElement<'_>, value);

mago_span::span_of_fields!(VariadicArrayElement<'_>, ellipsis, value);

mago_span::span_of_fields!(MissingArrayElement, comma);
