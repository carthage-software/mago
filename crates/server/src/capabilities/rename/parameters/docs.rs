use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_phpdoc_syntax::cst::{AssertSubject, TagValue};
use mago_phpdoc_syntax::parser::PHPDocParser;
use mago_span::{Position, Span};
use mago_syntax::token::TokenKind;

use crate::lookup::DocblockAnchor;
use crate::semantic_index::{SemanticIndex, SymbolKind};
use crate::{Range, Server, SymbolLocation};

use super::super::phpdoc;
use super::Parameter;

pub(super) fn collect(
    server: &Server,
    file: &File,
    parameter: &Parameter,
    index: &SemanticIndex,
    locations: &mut Vec<SymbolLocation>,
) {
    collect_inline(server, file, parameter, index, locations);
    let Some(comment) = server.docblock_before(file, parameter.function.start.offset, DocblockAnchor::DeclarationStart)
    else {
        return;
    };
    let start = (comment.as_ptr().addr() - file.contents.as_ptr().addr()) as u32;
    let span = Span::new(file.id, Position::new(start), Position::new(start + comment.len() as u32));
    let arena = LocalArena::new();
    let document = PHPDocParser::parse_without_trivia(&arena, comment, span);
    for tag in document.tags() {
        let variable = match tag.value {
            TagValue::Param(value) => value.parameter,
            TagValue::TypelessParam(value) => Some(value.parameter),
            TagValue::ParamOut(value) => Some(value.parameter),
            TagValue::ParamClosureThis(value) => Some(value.parameter),
            TagValue::ParamImmediatelyInvokedCallable(value) => Some(value.parameter),
            TagValue::ParamLaterInvokedCallable(value) => Some(value.parameter),
            TagValue::Assert(value) | TagValue::AssertIfTrue(value) | TagValue::AssertIfFalse(value) => {
                Some(subject_variable(value.subject))
            }
            _ => None,
        };
        if let Some(variable) = variable {
            collect_variable(variable.span, variable.value, parameter, locations);
        }
    }
    collect_type_variables(Some(phpdoc::tag_names(&document).names), parameter, locations);
}

fn collect_inline(
    server: &Server,
    file: &File,
    parameter: &Parameter,
    index: &SemanticIndex,
    locations: &mut Vec<SymbolLocation>,
) {
    let Some(declaration) = index.at_offset(parameter.declaration.start.offset) else { return };
    let function = Range::from(parameter.function);
    let classes: Vec<_> = server
        .codebase()
        .class_likes
        .values()
        .filter(|class| class.span.file_id == file.id)
        .map(|class| Range::from(class.span))
        .collect();
    for token in server
        .lex(file)
        .into_iter()
        .filter(|token| token.kind == TokenKind::DocBlockComment && function.contains(token.start.offset))
    {
        let Some(scope) = index.scope_at(token.start.offset) else { continue };
        // A nested class body does not bind variables from its enclosing function.
        if classes.iter().any(|class| class.start > scope.range.start && class.contains(token.start.offset))
            || binding_at(index, &parameter.name, token.start.offset, scope.range) != Some(declaration.symbol)
        {
            continue;
        }
        let arena = LocalArena::new();
        let document = PHPDocParser::parse_without_trivia(&arena, token.value, token.span_for(file.id));
        for tag in document.tags() {
            let variable = match tag.value {
                TagValue::Var(value) => {
                    collect_type_variables(phpdoc::type_names(value.r#type), parameter, locations);
                    value.variable
                }
                TagValue::Trace(value) => Some(value.variable),
                _ => None,
            };
            if let Some(variable) = variable {
                collect_variable(variable.span, variable.value, parameter, locations);
            }
        }
    }
}

fn binding_at(index: &SemanticIndex, name: &[u8], offset: u32, scope: Range) -> Option<u32> {
    let next = index.occurrences.partition_point(|occurrence| occurrence.range.start < offset);
    // A preceding occurrence records rebinding by `global`; implicit captures
    // may first appear after the comment, within the same lexical scope.
    index.occurrences[..next]
        .iter()
        .rev()
        .chain(index.occurrences[next..].iter())
        .find(|occurrence| {
            let symbol = &index.symbols[occurrence.symbol as usize];
            symbol.kind == SymbolKind::Variable
                && symbol.name.as_ref() == name
                && index.scope_at(occurrence.range.start).is_some_and(|candidate| candidate.range == scope)
        })
        .map(|occurrence| occurrence.symbol)
}

fn collect_type_variables(
    names: Option<Vec<phpdoc::Name<'_>>>,
    parameter: &Parameter,
    locations: &mut Vec<SymbolLocation>,
) {
    for name in names.into_iter().flatten() {
        if matches!(name.kind, phpdoc::NameKind::Variable) {
            collect_variable(name.identifier.span, name.identifier.value, parameter, locations);
        }
    }
}

fn subject_variable(subject: AssertSubject<'_>) -> mago_phpdoc_syntax::cst::Variable<'_> {
    match subject {
        AssertSubject::Parameter { variable } => variable,
        AssertSubject::Method { object, .. } | AssertSubject::Property { object, .. } => subject_variable(*object),
    }
}

fn collect_variable(span: Span, name: &[u8], parameter: &Parameter, locations: &mut Vec<SymbolLocation>) {
    if name.strip_prefix(b"$") == Some(parameter.name.as_slice()) {
        let range = Range::new(span.start.offset + 1, span.end.offset);
        locations.push(SymbolLocation { file: span.file_id, range });
    }
}
