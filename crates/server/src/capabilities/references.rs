use mago_database::DatabaseReader;
use mago_database::file::FileId;
use mago_database::file::FileType;

use crate::Server;
use crate::call_analysis::ImplicitCalls;
use crate::capabilities::rename::{parameter_references, phpdoc_class_at, promoted_parameter_at};
use crate::doc_names::DocName;
use crate::domain::SymbolLocation;
use crate::file_analysis::FileAnalysis;
use crate::semantic_index::SymbolKind;
use crate::symbol_resolution::{
    declared_member_at, may_refer_to, members_at, methods_at, resolved_symbol_name, same_name,
};

impl Server {
    pub fn get_references(&mut self, file_id: FileId, offset: u32, include_declaration: bool) -> Vec<SymbolLocation> {
        let mut targets = Vec::new();
        if let Some(span) = declared_member_at(self, file_id, offset) {
            targets.push(span);
        }
        if let Some(editor) = self.editor_file(file_id) {
            targets.extend(methods_at(&editor, offset).iter().filter_map(|method| method.declaration));
            targets.extend(members_at(&editor, offset).iter().filter_map(|member| member.declaration));
        }
        if !targets.is_empty() {
            let mut locations = Vec::new();
            if include_declaration {
                locations.extend(targets.iter().copied().map(SymbolLocation::from));
            }
            let implicit = ImplicitCalls::of(self.database(), &targets);
            let files: Vec<_> = self.database().files_with_type(FileType::Host).collect();
            for file in files {
                let Some(editor) = self.editor_file(file.id) else { continue };
                if !implicit.is_empty()
                    && let Some(analysis) = self.file_analysis_for(file.id)
                {
                    locations.extend(
                        implicit
                            .ranges(self.codebase(), &file, &analysis, Some(&editor), &targets, false)
                            .map(|range| SymbolLocation { file: file.id, range }),
                    );
                }
                let methods = editor.methods.iter().map(|row| (row.declaration, row.selector_span));
                let members = editor.members.iter().map(|row| (row.declaration, row.selector_span));
                locations.extend(
                    methods
                        .chain(members)
                        .filter(|(declaration, _)| declaration.is_some_and(|span| targets.contains(&span)))
                        .map(|(_, range)| SymbolLocation { file: file.id, range: range.into() }),
                );
            }
            for span in targets {
                locations.extend(
                    parameter_references(self, span.file_id, span.start.offset, include_declaration, None)
                        .into_iter()
                        .flatten(),
                );
            }
            locations.sort_unstable();
            locations.dedup();
            return locations;
        }
        let Some(analysis) = self.file_analysis_for(file_id) else { return Vec::new() };
        let index = analysis.semantic();
        let alias = index
            .imports
            .iter()
            .position(|binding| binding.alias_range.is_some_and(|range| range.contains(offset)))
            .map(|id| id as u32)
            .or_else(|| {
                let occurrence = index.at_offset(offset)?;
                occurrence
                    .alias_range
                    .filter(|range| range.contains(offset) && *range != occurrence.selection_range)?;
                occurrence.import
            });
        if let Some(id) = alias {
            let binding = &index.imports[id as usize];
            let mut locations = Vec::new();
            if include_declaration {
                locations.push(SymbolLocation { file: file_id, range: binding.name_range() });
            }
            locations.extend(
                index
                    .occurrences
                    .iter()
                    .filter(|entry| entry.import == Some(id))
                    .filter_map(|entry| entry.alias_range.map(|range| SymbolLocation { file: file_id, range })),
            );
            locations.extend(
                self.documented(file_id, &analysis, |name| name.import == Some(id))
                    .filter_map(|name| name.alias_range.map(|range| SymbolLocation { file: file_id, range })),
            );
            locations.sort_unstable_by_key(|location| location.range.start);
            return locations;
        }
        if let Some(declaration) = promoted_parameter_at(self, file_id, offset) {
            return self.get_references(declaration.file_id, declaration.start.offset, include_declaration);
        }
        if let Some(locations) = parameter_references(self, file_id, offset, include_declaration, None) {
            return locations;
        }
        let (kind, name) = if let Some(occurrence) = index.at_offset(offset) {
            let symbol = &index.symbols[occurrence.symbol as usize];
            if symbol.kind == SymbolKind::Variable {
                return index
                    .occurrences
                    .iter()
                    .filter(|entry| entry.symbol == occurrence.symbol && (include_declaration || !entry.declaration))
                    .map(|entry| SymbolLocation { file: file_id, range: entry.range })
                    .collect();
            }
            let Ok(file) = self.database().get(&file_id) else { return Vec::new() };
            (symbol.kind, resolved_symbol_name(self.codebase(), &file.contents, index, occurrence).to_vec())
        } else if let Some((class, _)) = phpdoc_class_at(self, file_id, offset) {
            (SymbolKind::ClassLike, class.as_bytes().to_vec())
        } else {
            return Vec::new();
        };
        let mut locations = self.name_references(kind, &name, include_declaration);
        if kind == SymbolKind::ClassLike {
            for id in self.host_files() {
                let Some(analysis) = self.file_analysis_for(id) else { continue };
                locations.extend(
                    self.documented(id, &analysis, |found| found.name.eq_ignore_ascii_case(&name))
                        .map(|found| SymbolLocation { file: id, range: found.range }),
                );
            }
            locations.sort_unstable();
        }
        locations
    }

    pub(crate) fn documented<'names>(
        &mut self,
        file: FileId,
        analysis: &'names FileAnalysis,
        wanted: impl Fn(&DocName) -> bool,
    ) -> impl Iterator<Item = &'names DocName> {
        analysis
            .doc_names
            .iter()
            .filter(move |name| wanted(name))
            .filter(move |name| !name.shadowed || phpdoc_class_at(self, file, name.range.start).is_some())
    }

    pub(crate) fn host_files(&self) -> Vec<FileId> {
        self.database().files_with_type(FileType::Host).map(|file| file.id).collect()
    }

    pub(crate) fn name_references(
        &mut self,
        kind: SymbolKind,
        name: &[u8],
        include_declaration: bool,
    ) -> Vec<SymbolLocation> {
        let mut locations = Vec::new();
        for id in self.host_files() {
            let Some(analysis) = self.file_analysis_for(id) else { continue };
            let Ok(file) = self.database().get(&id) else { continue };
            let index = analysis.semantic();
            let candidate = |candidate: &crate::semantic_index::SymbolKey| {
                candidate.kind == kind && may_refer_to(kind, &candidate.name, name)
            };
            if !index.symbols.iter().any(candidate) {
                continue;
            }
            locations.extend(
                index
                    .occurrences
                    .iter()
                    .filter(|entry| {
                        candidate(&index.symbols[entry.symbol as usize])
                            && (include_declaration || !entry.declaration)
                            && same_name(
                                kind,
                                resolved_symbol_name(self.codebase(), &file.contents, index, entry),
                                name,
                            )
                    })
                    .map(|entry| SymbolLocation { file: id, range: entry.range }),
            );
        }
        locations.sort_unstable();
        locations
    }
}
