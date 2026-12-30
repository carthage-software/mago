use mago_database::DatabaseReader;
use mago_database::file::FileId;

use crate::Range;
use crate::Server;
use crate::call_analysis::ImplicitCalls;
use crate::capabilities::rename::{parameter_references, promoted_parameter_at};
use crate::semantic_index::SymbolKind;
use crate::symbol_resolution::{declared_member_at, members_at, methods_at};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HighlightKind {
    Text,
    Read,
    Write,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Highlight {
    pub range: Range,
    pub kind: HighlightKind,
}

impl Server {
    pub fn get_document_highlights(&mut self, file: FileId, offset: u32) -> Vec<Highlight> {
        let mut out = Vec::new();
        let mut targets: Vec<_> = declared_member_at(self, file, offset).into_iter().collect();
        if let Some(editor) = self.editor_file(file) {
            targets.extend(
                methods_at(&editor, offset)
                    .iter()
                    .filter(|row| !row.dynamic && !row.magic && !row.uncertain)
                    .filter_map(|row| row.declaration),
            );
            targets.extend(
                members_at(&editor, offset)
                    .iter()
                    .filter(|row| !row.dynamic && !row.magic && !row.uncertain)
                    .filter_map(|row| row.declaration),
            );
        }
        if targets.is_empty() {
            targets.extend(promoted_parameter_at(self, file, offset));
        }
        let parameters: Vec<_> = if targets.is_empty() {
            vec![(file, offset)]
        } else {
            targets.iter().map(|span| (span.file_id, span.start.offset)).collect()
        };
        for (declared, offset) in parameters {
            out.extend(
                parameter_references(self, declared, offset, true, Some(file))
                    .into_iter()
                    .flatten()
                    .map(|location| Highlight { range: location.range, kind: HighlightKind::Text }),
            );
        }
        if let Some(editor) = self.editor_file(file) {
            let methods = editor
                .methods
                .iter()
                .filter(|row| !row.dynamic && !row.magic && !row.uncertain)
                .map(|row| (row.declaration, row.selector_span, HighlightKind::Read));
            let members = editor.members.iter().filter(|row| !row.dynamic && !row.magic && !row.uncertain).map(|row| {
                let kind = if row.write { HighlightKind::Write } else { HighlightKind::Read };
                (row.declaration, row.selector_span, kind)
            });
            out.extend(
                methods
                    .chain(members)
                    .filter(|(declaration, ..)| declaration.is_some_and(|span| targets.contains(&span)))
                    .map(|(_, range, kind)| Highlight { range: range.into(), kind }),
            );
            let implicit = ImplicitCalls::of(self.database(), &targets);
            if !implicit.is_empty()
                && let Some(analysis) = self.file_analysis_for(file)
                && let Ok(source) = self.database().get(&file)
            {
                out.extend(
                    implicit
                        .ranges(self.codebase(), &source, &analysis, Some(&editor), &targets, true)
                        .map(|range| Highlight { range, kind: HighlightKind::Read }),
                );
            }
        }
        if !targets.is_empty() {
            out.extend(
                targets
                    .iter()
                    .filter(|span| span.file_id == file)
                    .map(|span| Highlight { range: Range::from(*span), kind: HighlightKind::Text }),
            );
        } else if let Some(analysis) = self.file_analysis_for(file) {
            let index = analysis.semantic();
            let text = |range: Range| Highlight { range, kind: HighlightKind::Text };
            // A name imported without an alias is the class's own name.
            let aliased = |import: Option<u32>, alias: Option<Range>, name: Range| {
                alias == Some(name) && import.is_some_and(|id| index.imports[id as usize].alias_range.is_some())
            };
            let selected = index.at_offset(offset);
            let documented = if selected.is_none() {
                self.documented(file, &analysis, |name| name.range.contains(offset)).next()
            } else {
                None
            };
            let used = selected
                .map(|entry| (entry.import, entry.alias_range, entry.selection_range))
                .or_else(|| documented.map(|name| (name.import, name.alias_range, name.selection_range)));
            let alias = index
                .imports
                .iter()
                .position(|binding| binding.alias_range.is_some_and(|range| range.contains(offset)))
                .map(|id| id as u32)
                .or_else(|| {
                    let (import, alias, name) = used?;
                    alias.filter(|range| {
                        range.contains(offset) && (*range != name || aliased(import, Some(*range), name))
                    })?;
                    import
                });
            if let Some(alias) = alias {
                out.push(text(index.imports[alias as usize].name_range()));
                let entries = index.occurrences.iter().filter(|entry| entry.import == Some(alias));
                out.extend(entries.filter_map(|entry| entry.alias_range).map(text));
                let names = self.documented(file, &analysis, |name| name.import == Some(alias));
                out.extend(names.filter_map(|name| name.alias_range).map(text));
            } else {
                let symbol = selected.map(|entry| entry.symbol as usize).or_else(|| {
                    index.symbols.iter().position(|symbol| {
                        symbol.kind == SymbolKind::ClassLike
                            && documented.is_some_and(|name| name.name.eq_ignore_ascii_case(&symbol.name))
                    })
                });
                if let Some(symbol) = symbol {
                    let variable = index.symbols[symbol].kind == SymbolKind::Variable;
                    out.extend(
                        index
                            .occurrences
                            .iter()
                            .filter(|entry| {
                                entry.symbol as usize == symbol
                                    && !aliased(entry.import, entry.alias_range, entry.selection_range)
                            })
                            .map(|entry| text(if variable { entry.range } else { entry.selection_range })),
                    );
                }
                let class = documented.map(|name| &name.name).or_else(|| {
                    symbol
                        .map(|symbol| &index.symbols[symbol])
                        .filter(|symbol| symbol.kind == SymbolKind::ClassLike)
                        .map(|symbol| &symbol.name)
                });
                if let Some(class) = class {
                    let names = self.documented(file, &analysis, |name| {
                        name.name.eq_ignore_ascii_case(class)
                            && !aliased(name.import, name.alias_range, name.selection_range)
                    });
                    out.extend(names.map(|name| text(name.selection_range)));
                }
            }
        }
        out.sort_unstable_by_key(|highlight| (highlight.range, highlight.kind));
        // A read/write access can have several analyzer rows; prefer its write marker.
        out.reverse();
        out.dedup_by_key(|highlight| highlight.range);
        out.reverse();
        out
    }
}
