use mago_span::Span;

use crate::cst::cst::expression::Expression;
use crate::cst::cst::keyword::Keyword;
use crate::cst::cst::terminator::Terminator;
use crate::cst::sequence::TokenSeparatedSequence;

/// Represents a PHP `<?=` statement.
///
/// # Examples
///
/// ```php
/// <?= "Hello, World!" ?>
/// <?= $a, $b, $c;
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct EchoTag<'arena> {
    pub tag: Span,
    pub values: TokenSeparatedSequence<'arena, &'arena Expression<'arena>>,
    pub terminator: Terminator<'arena>,
}

/// Represents a PHP `echo` statement.
///
/// # Examples
///
/// ```php
/// <?php
///
/// echo "Hello, World!";
/// echo $a, $b, $c;
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Echo<'arena> {
    pub echo: Keyword<'arena>,
    pub values: TokenSeparatedSequence<'arena, &'arena Expression<'arena>>,
    pub terminator: Terminator<'arena>,
}

mago_span::span_of_fields!(EchoTag<'_>, tag, terminator);

mago_span::span_of_fields!(Echo<'_>, echo, terminator);
