use foldhash::HashMap;
use mago_database::file::{File, FileId};

use crate::Server;
use crate::semantic_index::{SemanticIndex, SymbolKind};
use crate::{Range, RefusalReason, RenameRefusal, TextReplacement};

use super::{NO_SYMBOL, phpdoc, valid_name};

/// The import whose alias stands at `offset`. A name imported without an alias is the symbol's own name.
pub(super) fn at(index: &SemanticIndex, offset: u32) -> Option<(u32, Range)> {
    if let Some((id, range)) = index.imports.iter().enumerate().find_map(|(id, binding)| {
        binding.alias_range.filter(|range| range.contains(offset)).map(|range| (id as u32, range))
    }) {
        return Some((id, range));
    }
    let occurrence = index.at_offset(offset)?;
    let id = occurrence.import.filter(|id| index.imports[*id as usize].alias_range.is_some())?;
    Some((id, occurrence.alias_range.filter(|range| range.contains(offset))?))
}

pub(super) fn can_rename(
    index: &SemanticIndex,
    file: &File,
    import: u32,
    server: &Server,
) -> Result<(), RenameRefusal> {
    let binding = &index.imports[import as usize];
    phpdoc::alias_locations(server, file, binding, &binding.alias).map(drop)
}

pub(super) fn compute(
    index: &SemanticIndex,
    file: &File,
    import: u32,
    new_name: &str,
    server: &Server,
) -> Result<HashMap<FileId, Vec<TextReplacement>>, RenameRefusal> {
    let binding = &index.imports[import as usize];
    valid_name(file, binding.kind, new_name)?;
    if let Some(range) = native_conflict(index, file, import, new_name) {
        return Err(RenameRefusal::at(RefusalReason::AliasTaken, file.id, range));
    }
    let doc_locations = phpdoc::alias_locations(server, file, binding, new_name.as_bytes())?;
    let target = &file.contents[binding.target_range.start as usize..binding.target_range.end as usize];
    let range = binding.alias_range.ok_or(NO_SYMBOL)?;
    // `use Name as Name` needs no alias. Keep it if a comment stands beside it.
    let (range, replacement) = if target.rsplit(|byte| *byte == b'\\').next() == Some(new_name.as_bytes())
        && file.contents[binding.target_range.end as usize..range.start as usize]
            .trim_ascii()
            .eq_ignore_ascii_case(b"as")
    {
        (Range::new(binding.target_range.end, range.end), String::new())
    } else {
        (range, new_name.to_owned())
    };
    let mut edits = vec![TextReplacement { range, new_text: replacement }];
    for occurrence in &index.occurrences {
        if occurrence.import == Some(import)
            && let Some(range) = occurrence.alias_range
        {
            edits.push(TextReplacement { range, new_text: new_name.to_owned() });
        }
    }
    edits.extend(doc_locations.into_iter().map(|range| TextReplacement { range, new_text: new_name.to_owned() }));
    Ok(HashMap::from_iter([(file.id, edits)]))
}

pub(super) fn native_conflict(index: &SemanticIndex, file: &File, import: u32, new_name: &str) -> Option<Range> {
    let binding = &index.imports[import as usize];
    let equal = |name: &[u8]| {
        if binding.kind == SymbolKind::Constant {
            name == new_name.as_bytes()
        } else {
            name.eq_ignore_ascii_case(new_name.as_bytes())
        }
    };
    index
        .imports
        .iter()
        .enumerate()
        .find(|(id, other)| {
            *id != import as usize
                && other.kind == binding.kind
                && other.namespace_range == binding.namespace_range
                && equal(&other.alias)
        })
        .map(|(_, other)| other.alias_range.unwrap_or(other.target_range))
        .or_else(|| {
            index
                .occurrences
                .iter()
                .find(|occurrence| {
                    // The target of a `use` is a full name, so it takes no name in this namespace.
                    if !binding.namespace_range.contains(occurrence.range.start)
                        || occurrence.import.is_some_and(|id| {
                            id == import || index.imports[id as usize].target_range == occurrence.range
                        })
                    {
                        return false;
                    }
                    let name = &file.contents[occurrence.range.start as usize..occurrence.range.end as usize];
                    let first = name.split(|byte| *byte == b'\\').next().unwrap_or(name);
                    let kind = index.symbols[occurrence.symbol as usize].kind;
                    (kind == binding.kind || (binding.kind == SymbolKind::ClassLike && first.len() < name.len()))
                        && equal(first)
                })
                .map(|occurrence| occurrence.range)
        })
}
