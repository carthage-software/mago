use mago_span::Span;

use crate::cst::cst::identifier::LocalIdentifier;
use crate::cst::cst::keyword::Keyword;
use crate::cst::cst::terminator::Terminator;

/// Represents a `goto` statement in PHP.
///
/// Example:
///
/// ```php
/// <?php
///
/// goto foo;
/// ```
///
/// or
///
/// ```php
/// <?php
///
/// goto foo
///
/// ?>
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Goto<'arena> {
    pub goto: Keyword<'arena>,
    pub label: LocalIdentifier<'arena>,
    pub terminator: Terminator<'arena>,
}

/// Represents a Go-To label statement in PHP.
///
/// Example:
///
/// ```php
/// <?php
///
/// foo:
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Label<'arena> {
    pub name: LocalIdentifier<'arena>,
    pub colon: Span,
}

mago_span::span_of_fields!(Goto<'_>, goto, terminator);

mago_span::span_of_fields!(Label<'_>, name, colon);
