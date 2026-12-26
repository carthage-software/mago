use mago_database::DatabaseReader;
use mago_database::file::{FileId, FileType};
use mago_syntax::token::{Token, TokenKind};

use crate::call_analysis::cursor::{CallCursor, Frame, advance};
use crate::call_analysis::targets::resolve_signature_targets;
use crate::capabilities::rename::STALE;
use crate::{Range, RefusalReason, RenameRefusal, Server, SymbolLocation};

use super::{Parameter, parameter_for_call};

pub(super) fn selected(
    server: &mut Server,
    file: FileId,
    offset: u32,
) -> Result<Option<(Parameter, Range)>, RenameRefusal> {
    let file = server.database().get(&file).map_err(|_| STALE)?;
    let tokens = server.significant_tokens(&file);
    for call in labels(&tokens) {
        let label = tokens[call.argument_start];
        let range = Range::from(&label);
        if !range.contains(offset) {
            continue;
        }
        let unresolved = RenameRefusal::at(RefusalReason::Unresolved, file.id, range);
        let targets = resolve_signature_targets(server, file.id, &tokens, &call);
        let first = targets.first().ok_or(unresolved)?;
        let parameter = parameter_for_call(server, first, label.value).ok_or(unresolved)?;
        if targets.iter().any(|target| target.uncertain || parameter_for_call(server, target, label.value).is_none()) {
            return Err(unresolved);
        }
        return Ok(Some((parameter, range)));
    }
    Ok(None)
}

pub(super) fn named(server: &mut Server, file: FileId, offset: u32) -> Vec<Parameter> {
    let Ok(file) = server.database().get(&file) else { return Vec::new() };
    let tokens = server.significant_tokens(&file);
    let Some(call) = labels(&tokens).into_iter().find(|call| {
        let label = tokens[call.argument_start];
        Range::from(&label).contains(offset)
    }) else {
        return Vec::new();
    };
    let targets = resolve_signature_targets(server, file.id, &tokens, &call);
    targets
        .iter()
        .filter_map(|target| parameter_for_call(server, target, tokens[call.argument_start].value))
        .filter(|parameter| parameter.declaration != parameter.function)
        .collect()
}

pub(super) fn references(server: &mut Server, parameters: &[Parameter], only: Option<FileId>) -> Vec<SymbolLocation> {
    let mut locations = Vec::new();
    let files: Vec<_> = match only {
        Some(file) => server.database().get(&file).into_iter().collect(),
        None => server.database().files_with_type(FileType::Host).collect(),
    };
    for file in files {
        if !parameters.iter().any(|parameter| memchr::memmem::find(&file.contents, &parameter.name).is_some()) {
            continue;
        }
        let tokens = server.significant_tokens(&file);
        for call in labels(&tokens) {
            let label = tokens[call.argument_start];
            if !parameters.iter().any(|parameter| !parameter.variadic && parameter.name == label.value) {
                continue;
            }
            let targets = resolve_signature_targets(server, file.id, &tokens, &call);
            if targets
                .iter()
                .filter_map(|target| parameter_for_call(server, target, label.value))
                .any(|binding| parameters.iter().any(|parameter| parameter.declaration == binding.declaration))
            {
                locations.push(SymbolLocation { file: file.id, range: Range::from(&label) });
            }
        }
    }
    locations
}

pub(super) fn collect(
    server: &mut Server,
    parameters: &[Parameter],
    new_name: Option<&str>,
    locations: &mut Vec<SymbolLocation>,
) -> Result<(), RenameRefusal> {
    if parameters.iter().all(|parameter| parameter.variadic) {
        return Ok(());
    }
    let files: Vec<_> = server.database().files_with_type(FileType::Host).collect();
    for file in files {
        // Most files have no argument labels; keep them out of the token cache.
        if !file.contents.contains(&b':') {
            continue;
        }
        let tokens = server.significant_tokens(&file);
        for call in labels(&tokens) {
            let label = tokens[call.argument_start];
            let range = Range::from(&label);
            let matches_name = parameters.iter().any(|parameter| !parameter.variadic && parameter.name == label.value);
            let captures_name = new_name.is_some_and(|name| name.as_bytes() == label.value);
            if !matches_name && !captures_name {
                continue;
            }
            let targets = resolve_signature_targets(server, file.id, &tokens, &call);
            // Keep known origins even when a partial's remaining names disagree.
            // Skipping such a call could leave an affected argument unchanged.
            if targets.iter().any(|target| {
                (target.uncertain || target.signature(server.codebase()).is_none())
                    && parameters.iter().any(|parameter| parameter.callable == target.key)
            }) {
                return Err(RenameRefusal::at(RefusalReason::Unresolved, file.id, range));
            }
            if !matches_name {
                if targets.iter().any(|target| {
                    server.codebase().get_function_like(&target.key).is_some_and(|function| {
                        parameters.iter().any(|parameter| !parameter.variadic && parameter.function == function.span)
                    })
                }) {
                    return Err(RenameRefusal::at(RefusalReason::NamedArgTaken, file.id, range));
                }
                continue;
            }
            let bindings: Vec<_> =
                targets.iter().map(|target| parameter_for_call(server, target, label.value)).collect();
            let affected = |binding: &Option<Parameter>| {
                binding.as_ref().is_some_and(|binding| {
                    parameters.iter().any(|parameter| parameter.declaration == binding.declaration)
                })
            };
            if !bindings.iter().any(affected) {
                continue;
            }
            if targets.iter().any(|target| target.uncertain) || !bindings.iter().all(affected) {
                return Err(RenameRefusal::at(RefusalReason::Unresolved, file.id, range));
            }
            locations.push(SymbolLocation { file: file.id, range });
        }
    }
    Ok(())
}

/// Walk delimiter frames once. A colon is a label only at an argument's start,
/// so ternaries, return types, array keys and statement labels stay untouched.
fn labels<'a>(tokens: &[Token<'a>]) -> Vec<CallCursor<'a>> {
    let mut frames = Vec::new();
    let mut labels = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind == TokenKind::Colon
            && let [parents @ .., Frame { kind: TokenKind::LeftParenthesis, open: open @ 1.., start, argument }] =
                &*frames
            && index == start + 1
            && tokens[*start].kind.is_identifier_maybe_reserved()
        {
            labels.push(CallCursor {
                name: open - 1,
                open: *open,
                argument_start: *start,
                argument: *argument,
                argument_name: Some(tokens[*start].value),
                attribute: parents.last().is_some_and(|frame| frame.kind == TokenKind::HashLeftBracket),
            });
        }
        advance(&mut frames, index, token.kind);
    }
    labels
}
