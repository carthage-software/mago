use foldhash::HashSet;
use mago_allocator::LocalArena;
use mago_database::DatabaseReader;
use mago_database::file::FileId;
use mago_orchestrator::local;
use mago_phpdoc_syntax::cst::r#type::Type;
use mago_phpdoc_syntax::cst::{AssertPattern, Document, Identifier, TagValue, TemplateTagValue};
use mago_phpdoc_syntax::error::ParseError;
use mago_span::{Position, Span};
use mago_syntax::token::TokenKind;
use mago_word::Word;

use crate::{Range, Server};

mod bindings;
mod edits;
mod types;

pub(super) use edits::{alias_locations, class_locations};

#[derive(Clone, Copy)]
pub(crate) struct Name<'arena> {
    pub identifier: Identifier<'arena>,
    pub kind: NameKind,
}

#[derive(Clone, Copy)]
pub(crate) enum NameKind {
    Type {
        generic: bool,
    },
    Class,
    Variable,
    /// The target of a tag such as `@see`, which PHP and Mago never resolve.
    Link,
}

pub(crate) struct Names<'arena> {
    pub names: Vec<Name<'arena>>,
    pub unread: Vec<Span>,
}

impl<'arena> Name<'arena> {
    fn class(identifier: Identifier<'arena>) -> Self {
        Self { identifier, kind: NameKind::Class }
    }
}

pub(crate) fn class_at(server: &mut Server, file_id: FileId, offset: u32) -> Option<(Word, Range)> {
    let file = server.database().get(&file_id).ok()?;
    let analysis = server.file_analysis_for(file_id)?;
    let tokens = server.lex(&file);
    let token = &tokens[tokens.partition_point(|token| token.start.offset <= offset).checked_sub(1)?];
    if token.kind != TokenKind::DocBlockComment || offset >= crate::lookup::token_end(token) {
        return None;
    }
    let arena = LocalArena::new();
    let document = local::parse_phpdoc_without_trivia(&arena, token.value, token.span_for(file.id));
    let name = names(&document, token.value).names.into_iter().find(|name| {
        !matches!(name.kind, NameKind::Variable)
            && name.identifier.span.start.offset <= offset
            && offset <= name.identifier.span.end.offset
    })?;
    let resolved =
        analysis.scope_at(token.start.offset).resolve_str(mago_names::kind::NameKind::Default, name.identifier.value).0;
    let class = server.codebase().get_class_like(&resolved)?.name;
    let mut bindings = bindings::by_file(server.codebase(), &HashSet::from_iter([file.id]));
    let bindings = bindings.entry(file.id).or_default();
    bindings.include_docblocks(&tokens);
    if bindings.is_type_bound(&name, name.identifier.value)
        || bindings::is_method_template(&name, name.identifier.value, &document)
    {
        return None;
    }

    Some((class, Range::from(name.identifier.span)))
}

pub(crate) fn names<'arena>(document: &Document<'arena>, comment: &'arena [u8]) -> Names<'arena> {
    let mut found = tag_names(document);
    links(comment, document.span, &mut found.names);
    found
}

pub(super) fn type_names<'arena>(ty: &Type<'arena>) -> Option<Vec<Name<'arena>>> {
    let mut names = Vec::new();
    types::collect(ty, &mut names)?;
    Some(names)
}

pub(super) fn tag_names<'arena>(document: &Document<'arena>) -> Names<'arena> {
    let mut names = Vec::new();
    let mut unread = Vec::new();
    let mut failures = 0usize;
    for error in document.errors {
        match error {
            ParseError::UnclosedCodeBlock(span) => unread.push(*span),
            // These end before the next tag.
            ParseError::UnclosedInlineTag(_)
            | ParseError::UnclosedInlineCode(_)
            | ParseError::MalformedCodeBlock(_) => {}
            _ => failures += 1,
        }
    }
    let mut tags = document.tags().peekable();
    while let Some(tag) = tags.next() {
        let end = tags.peek().map_or(document.span.end, |next| next.at.start);
        let read = names.len();
        match tag.value {
            TagValue::Generic(_) if is_link(tag.name.value) || is_prose(tag.name.value) => {}
            // An annotation names its class as the tag.
            TagValue::Generic(_) => unread.push(Span::new(document.span.file_id, tag.at.start, end)),
            TagValue::Invalid(_) => {
                failures = failures.saturating_sub(1);
                unread.push(Span::new(document.span.file_id, tag.name.span.end, end));
            }
            value => {
                if collect(value, &mut names).is_none() {
                    names.truncate(read);
                    unread.push(Span::new(document.span.file_id, tag.name.span.end, end));
                }
            }
        }
    }
    if failures > 0 {
        unread.push(document.span);
    }
    Names { names, unread }
}

fn links<'arena>(comment: &'arena [u8], span: Span, names: &mut Vec<Name<'arena>>) {
    for (at, _) in comment.iter().enumerate().filter(|(_, byte)| **byte == b'@') {
        if !comment[..at].last().is_some_and(|byte| byte.is_ascii_whitespace() || matches!(byte, b'{' | b'*')) {
            continue;
        }
        let rest = &comment[at + 1..];
        let (tag, rest) = rest.split_at(rest.iter().take_while(|byte| byte.is_ascii_alphabetic()).count());
        if !is_link(tag) {
            continue;
        }
        let (space, rest) = rest.split_at(rest.iter().take_while(|byte| matches!(byte, b' ' | b'\t')).count());
        let (value, rest) = rest.split_at(rest.iter().take_while(|byte| is_name_byte(**byte)).count());
        let ends = match rest {
            [b':', b':', ..] => true,
            // Without a class, these name a method.
            _ if tag.eq_ignore_ascii_case(b"dataProvider") || tag.eq_ignore_ascii_case(b"depends") => false,
            [b'.', next, ..] => !next.is_ascii_alphanumeric(),
            [byte, ..] => byte.is_ascii_whitespace() || matches!(byte, b'}' | b',' | b';' | b')' | b'.'),
            [] => true,
        };
        if space.is_empty() || value.is_empty() || !ends {
            continue;
        }
        let start = span.start.offset + (at + 1 + tag.len() + space.len()) as u32;
        let span = Span::new(span.file_id, Position::new(start), Position::new(start + value.len() as u32));
        names.push(Name { identifier: Identifier { span, value }, kind: NameKind::Link });
    }
}

const fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'\\') || byte >= 0x80
}

fn is_link(tag: &[u8]) -> bool {
    [
        b"see".as_slice(),
        b"link",
        b"covers",
        b"coversDefaultClass",
        b"uses",
        b"usesDefaultClass",
        b"dataProvider",
        b"depends",
    ]
    .iter()
    .any(|link| tag.eq_ignore_ascii_case(link))
}

/// Tags without a parser whose text never names a class for a tool to resolve.
fn is_prose(tag: &[u8]) -> bool {
    let tag = tag.to_ascii_lowercase();
    [b"mago-".as_slice(), b"phpcs", b"phpstan-ignore", b"codecoverageignore"].iter().any(|name| tag.starts_with(name))
        || matches!(
            tag.as_slice(),
            b"author"
                | b"category"
                | b"copyright"
                | b"example"
                | b"fixme"
                | b"group"
                | b"immutable"
                | b"infection-ignore-all"
                | b"license"
                | b"noinspection"
                | b"note"
                | b"package"
                | b"psalm-suppress"
                | b"since"
                | b"source"
                | b"subpackage"
                | b"test"
                | b"testdox"
                | b"ticket"
                | b"todo"
                | b"version"
        )
}

fn collect<'arena>(value: TagValue<'arena>, names: &mut Vec<Name<'arena>>) -> Option<()> {
    match value {
        TagValue::Param(value) => types::collect(value.r#type, names)?,
        TagValue::ParamOut(value) => types::collect(value.r#type, names)?,
        TagValue::ParamClosureThis(value) => types::collect(value.r#type, names)?,
        TagValue::Return(value) | TagValue::RealReturn(value) => types::collect(value.r#type, names)?,
        TagValue::Var(value) => types::collect(value.r#type, names)?,
        TagValue::Throws(value) => types::collect(value.r#type, names)?,
        TagValue::Mixin(value) => types::collect(value.r#type, names)?,
        TagValue::SelfOut(value) => types::collect(value.r#type, names)?,
        TagValue::Template(value) => template(&value, names)?,
        TagValue::Extends(value) => types::collect(value.r#type, names)?,
        TagValue::Implements(value) => types::collect(value.r#type, names)?,
        TagValue::Use(value) => types::collect(value.r#type, names)?,
        TagValue::RequireExtends(value) => types::collect(value.r#type, names)?,
        TagValue::RequireImplements(value) => types::collect(value.r#type, names)?,
        TagValue::Sealed(value) => types::collect(value.r#type, names)?,
        TagValue::Inheritors(value) => types::collect(value.r#type, names)?,
        TagValue::Property(value) | TagValue::PropertyRead(value) | TagValue::PropertyWrite(value) => {
            if let Some(ty) = value.r#type {
                types::collect(ty, names)?;
            }
        }
        TagValue::Assert(value) | TagValue::AssertIfTrue(value) | TagValue::AssertIfFalse(value) => {
            if let AssertPattern::Type(ty) = value.pattern {
                types::collect(ty, names)?;
            }
        }
        TagValue::Where(value) => types::collect(value.r#type, names)?,
        TagValue::TypeAlias(value) => {
            for parameter in value.templates.iter().flat_map(|templates| templates.entries.iter()) {
                template(&parameter.template, names)?;
            }
            types::collect(value.r#type, names)?;
        }
        TagValue::TypeAliasImport(value) => names.push(Name::class(value.imported_from)),
        TagValue::Method(value) => {
            if let Some(ty) = value.return_type {
                types::collect(ty, names)?;
            }
            if let Some(templates) = value.templates {
                for parameter in templates.entries.iter() {
                    template(&parameter.template, names)?;
                }
            }
            for parameter in value.parameters.entries.iter() {
                if let Some(ty) = parameter.r#type {
                    types::collect(ty, names)?;
                }
                if let Some(default) = parameter.default {
                    types::constant(default.value, names);
                }
            }
        }
        _ => {}
    }
    Some(())
}

fn template<'arena>(value: &TemplateTagValue<'arena>, names: &mut Vec<Name<'arena>>) -> Option<()> {
    if let Some(bound) = value.bound {
        types::collect(bound.r#type, names)?;
    }
    if let Some(default) = value.default {
        types::collect(default.r#type, names)?;
    }
    Some(())
}
