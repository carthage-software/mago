use std::borrow::Cow;

use mago_analyzer::artifacts::editor::VariableTypes;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::union::TUnion;
use mago_database::file::File;
use mago_syntax::token::{Token, TokenKind};
use mago_word::word;

use crate::domain::{CompletionEntry, CompletionInsert, CompletionKind, Range};
use crate::file_analysis::FileAnalysis;
use crate::symbol_resolution::parameter_at;
use crate::{Server, lookup};

struct Site {
    bracket: usize,
    quote: Option<u8>,
    replace: Range,
}

pub(super) fn complete(
    server: &Server,
    file: &File,
    tokens: &[Token<'_>],
    analysis: &FileAnalysis,
    offset: u32,
) -> Option<Vec<CompletionEntry>> {
    let site = site(tokens, offset)?;
    let editor = server.editor_file(file.id)?;
    let base = lookup::previous(tokens, site.bracket)?;
    let union = match editor.array_types.ending_at(lookup::token_end(&tokens[base])) {
        Some(union) => Cow::Borrowed(union),
        None => Cow::Owned(chain_type(server, file, tokens, analysis, &editor.variable_types, base)?),
    };

    let mut entries: Vec<CompletionEntry> = Vec::new();
    for (key, value) in known_keys(&union) {
        let (label, text) = match (key, site.quote) {
            (ArrayKey::String(name), quote) => (
                String::from_utf8_lossy(name.as_bytes()).into_owned(),
                quoted(name.as_bytes(), quote.unwrap_or(b'\''), quote.is_none()),
            ),
            (ArrayKey::Integer(index), None) => (index.to_string(), index.to_string()),
            _ => continue,
        };
        let detail = value.get_id().to_string();
        if let Some(entry) = entries.iter_mut().find(|entry| entry.label == label) {
            let current = entry.detail.get_or_insert_default();
            if !current.split('|').any(|part| part == detail) {
                current.push('|');
                current.push_str(&detail);
            }

            continue;
        }

        entries.push(CompletionEntry {
            detail: Some(detail),
            filter_text: Some(if site.quote.is_some() { label.clone() } else { text.clone() }),
            insert: Some(CompletionInsert::Text(text)),
            replace: Some(site.replace),
            ..CompletionEntry::new(label, CompletionKind::Field)
        });
    }

    (!entries.is_empty()).then_some(entries)
}

fn site(tokens: &[Token<'_>], offset: u32) -> Option<Site> {
    let index = tokens.partition_point(|token| token.start.offset < offset).checked_sub(1)?;
    let token = &tokens[index];
    if matches!(token.kind, TokenKind::LiteralString | TokenKind::PartialLiteralString) {
        let quote = *token.value.first()?;
        let inside = offset < lookup::token_end(token) || token.kind == TokenKind::PartialLiteralString;
        let bracket = lookup::previous(tokens, index)?;
        return (inside && matches!(quote, b'\'' | b'"') && tokens[bracket].kind == TokenKind::LeftBracket)
            .then(|| Site { bracket, quote: Some(quote), replace: Range::new(token.start.offset + 1, offset) });
    }

    let bracket = if lookup::is_trivia(token.kind) {
        lookup::previous(tokens, index)?
    } else if lookup::token_end(token) == offset {
        index
    } else {
        return None;
    };

    (tokens[bracket].kind == TokenKind::LeftBracket).then(|| Site {
        bracket,
        quote: None,
        replace: Range::new(offset, offset),
    })
}

/// The type of `$variable['literal']...` ending at `base`, read from the variable's last known type
/// or, before any use, from its parameter declaration.
fn chain_type(
    server: &Server,
    file: &File,
    tokens: &[Token<'_>],
    analysis: &FileAnalysis,
    variables: &VariableTypes,
    mut base: usize,
) -> Option<TUnion> {
    let mut path = Vec::new();
    while tokens[base].kind == TokenKind::RightBracket {
        let key = lookup::previous(tokens, base)?;
        let bracket = lookup::previous(tokens, key)?;
        if tokens[bracket].kind != TokenKind::LeftBracket {
            return None;
        }

        path.push(literal_key(&tokens[key])?);
        base = lookup::previous(tokens, bracket)?;
    }

    let variable = &tokens[base];
    if variable.kind != TokenKind::Variable {
        return None;
    }

    let scopes = &analysis.semantic().scopes;
    let scope = |offset: u32| scopes.iter().rposition(|scope| scope.range.contains(offset));
    let own_scope = scope(variable.start.offset);
    let mut occurrences = tokens[..=base]
        .iter()
        .rev()
        .filter(|token| token.kind == TokenKind::Variable && token.value == variable.value)
        .filter(|token| scope(token.start.offset) == own_scope);
    let mut union = occurrences
        .clone()
        .find_map(|token| variables.at_offset(token.start.offset).map(|(_, union)| union.clone()))
        .or_else(|| {
            occurrences.find_map(|token| {
                let (parameter, _) = parameter_at(server.codebase(), file, analysis.semantic(), token.start.offset)?;
                Some(parameter.get_type_metadata()?.type_union.clone())
            })
        })?;
    for key in path.iter().rev() {
        union = value_type(&union, key)?;
    }

    Some(union)
}

fn literal_key(token: &Token<'_>) -> Option<ArrayKey> {
    match token.kind {
        TokenKind::LiteralInteger => std::str::from_utf8(token.value).ok()?.parse().ok().map(ArrayKey::Integer),
        TokenKind::LiteralString => {
            let quote = *token.value.first()?;
            let inner = token.value.get(1..token.value.len().checked_sub(1)?)?;
            if inner.contains(&b'\\') || (quote == b'"' && inner.contains(&b'$')) {
                return None;
            }

            Some(ArrayKey::from_string(word(inner)))
        }
        _ => None,
    }
}

fn value_type(union: &TUnion, key: &ArrayKey) -> Option<TUnion> {
    let mut types = Vec::new();
    for atomic in union.types.iter() {
        let value = match atomic {
            TAtomic::Array(TArray::Keyed(keyed)) => keyed
                .known_items
                .as_ref()
                .and_then(|items| items.get(key))
                .map(|(_, value)| value)
                .or_else(|| keyed.parameters.as_ref().map(|(_, value)| value.as_ref())),
            TAtomic::Array(TArray::List(list)) => match key {
                ArrayKey::Integer(index) => usize::try_from(*index)
                    .ok()
                    .and_then(|index| list.known_elements.as_ref()?.get(&index))
                    .map(|(_, value)| value)
                    .or(Some(list.element_type.as_ref())),
                _ => None,
            },
            _ => None,
        };
        types.extend(value.into_iter().flat_map(|value| value.types.iter().cloned()));
    }

    (!types.is_empty()).then(|| TUnion::from_vec(types))
}

fn known_keys(union: &TUnion) -> Vec<(ArrayKey, &TUnion)> {
    let mut keys = Vec::new();
    for atomic in union.types.iter() {
        match atomic {
            TAtomic::Array(TArray::Keyed(keyed)) => {
                keys.extend(
                    keyed.known_items.iter().flat_map(|items| items.iter()).map(|(key, (_, value))| (*key, value)),
                );
            }
            TAtomic::Array(TArray::List(list)) => keys.extend(
                list.known_elements
                    .iter()
                    .flat_map(|elements| elements.iter())
                    .map(|(index, (_, value))| (ArrayKey::Integer(*index as i64), value)),
            ),
            _ => {}
        }
    }

    keys
}

fn quoted(name: &[u8], quote: u8, wrap: bool) -> String {
    let quote = char::from(quote);
    let mut text = String::with_capacity(name.len() + 2);
    if wrap {
        text.push(quote);
    }

    for character in String::from_utf8_lossy(name).chars() {
        if character == '\\' || character == quote || (quote == '"' && character == '$') {
            text.push('\\');
        }

        text.push(character);
    }

    if wrap {
        text.push(quote);
    }

    text
}
