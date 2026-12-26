//! The tools, compiled once for [`LocalArena`].
//!
//! The parsers, linter and formatter are generic over their arena, so every crate that calls
//! them directly compiles its own copy. Call these functions to share one copy instead.

use std::ops::Range;

use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_database::file::FileId;
use mago_formatter::FormattedRange;
use mago_formatter::Formatter;
use mago_formatter::settings::FormatSettings;
use mago_linter::Linter;
use mago_linter::external::ExternalLintError;
use mago_linter::external::ExternalLinter;
use mago_names::ResolvedNames;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_phpdoc_syntax::cst::Document;
use mago_phpdoc_syntax::cst::r#type::Type;
use mago_phpdoc_syntax::parser::PHPDocParser;
use mago_reporting::IssueCollection;
use mago_span::Span;
use mago_syntax::cst::Program;
use mago_syntax::error::ParseError;
use mago_syntax::parser::parse_file_borrowed_with_settings;
use mago_syntax::parser::parse_file_content_with_settings;
use mago_syntax::settings::ParserSettings;
use mago_twig_syntax::cst::Template;
use mago_twig_syntax::parser::Parser as TwigParser;
use mago_twig_syntax::settings::ParserSettings as TwigParserSettings;

#[must_use]
pub fn parse_file<'arena>(
    arena: &'arena LocalArena,
    file: &'arena File,
    settings: ParserSettings,
) -> &'arena Program<'arena> {
    parse_file_borrowed_with_settings(arena, file, settings)
}

#[must_use]
pub fn parse_content<'arena>(
    arena: &'arena LocalArena,
    file_id: FileId,
    content: &[u8],
    settings: ParserSettings,
) -> &'arena Program<'arena> {
    parse_file_content_with_settings(arena, file_id, content, settings)
}

#[must_use]
pub fn parse_twig<'arena>(
    arena: &'arena LocalArena,
    file_id: FileId,
    content: &'arena [u8],
    settings: TwigParserSettings,
    recursion_limit: u16,
) -> &'arena Template<'arena> {
    TwigParser::new(arena, file_id, content, settings).with_recursion_limit(recursion_limit).parse(content, file_id)
}

#[must_use]
pub fn parse_phpdoc<'arena>(arena: &'arena LocalArena, file_id: FileId, content: &'arena [u8]) -> Document<'arena> {
    PHPDocParser::parse(arena, file_id, content)
}

#[must_use]
pub fn parse_phpdoc_without_trivia<'arena>(
    arena: &'arena LocalArena,
    content: &'arena [u8],
    span: Span,
) -> Document<'arena> {
    PHPDocParser::parse_without_trivia(arena, content, span)
}

/// # Errors
///
/// Returns the parse error if `content` is not a PHPDoc type.
pub fn parse_phpdoc_type<'arena>(
    arena: &'arena LocalArena,
    content: &'arena [u8],
    span: Span,
) -> Result<Type<'arena>, mago_phpdoc_syntax::error::ParseError> {
    mago_phpdoc_syntax::parser::parse_type(arena, content, span)
}

#[must_use]
pub fn resolve_names<'arena>(arena: &'arena LocalArena, program: &Program<'arena>) -> ResolvedNames<'arena> {
    NameResolver::new(arena).resolve(program)
}

/// # Errors
///
/// Returns an error if the external rules fail. Linting without them cannot fail.
pub fn lint<'arena>(
    linter: &Linter<'arena, LocalArena>,
    file: &File,
    program: &Program<'arena>,
    names: &ResolvedNames<'arena>,
    external: Option<&ExternalLinter>,
) -> Result<IssueCollection, ExternalLintError> {
    match external {
        Some(external) => linter.lint_with_external(file, program, names, external),
        None => Ok(linter.lint(file, program, names)),
    }
}

/// # Errors
///
/// Returns the parse error if the file is invalid.
pub fn format_file<'arena>(
    arena: &'arena LocalArena,
    php_version: PHPVersion,
    settings: FormatSettings,
    file: &File,
) -> Result<&'arena [u8], ParseError> {
    Formatter::new(arena, php_version, settings).format_file(file)
}

/// # Errors
///
/// Returns the parse error if the source or the resulting file is invalid.
pub fn format_range<'arena>(
    arena: &'arena LocalArena,
    php_version: PHPVersion,
    settings: FormatSettings,
    file: &File,
    range: Range<u32>,
) -> Result<Option<FormattedRange<'arena>>, ParseError> {
    Formatter::new(arena, php_version, settings).format_range(file, range)
}
