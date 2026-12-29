use foldhash::HashMap;
use mago_analyzer::artifacts::editor::MethodReference;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_database::DatabaseReader;
use mago_database::file::FileId;
use mago_database::file::FileType;
use mago_span::Span;
use mago_word::Word;

use crate::Server;
use crate::call_analysis::ImplicitCalls;
use crate::capabilities::rename::{parameter_references, phpdoc_class_at, promoted_parameter_at};
use crate::capabilities::type_hierarchy::declared_method_at;
use crate::doc_names::DocName;
use crate::domain::SymbolLocation;
use crate::file_analysis::FileAnalysis;
use crate::semantic_index::SymbolKind;
use crate::symbol_resolution::{
    declared_member_at, may_refer_to, members_at, method_name_span, methods_at, resolved_symbol_name, same_name,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Relation {
    Overridden(Word),
    Implementation(Word),
}

impl Relation {
    fn includes(self, codebase: &CodebaseMetadata, source: &[u8], call: &MethodReference) -> bool {
        let receiver = call.receiver_class.as_bytes();
        match self {
            Self::Overridden(class) => {
                !names_class(source, call) && codebase.is_instance_of(class.as_bytes(), receiver)
            }
            Self::Implementation(class) => codebase.is_instance_of(receiver, class.as_bytes()),
        }
    }
}

fn names_class(source: &[u8], call: &MethodReference) -> bool {
    let receiver = source.get(call.receiver_span.0 as usize..call.receiver_span.1 as usize).unwrap_or_default();
    call.static_access
        && !receiver.eq_ignore_ascii_case(b"static")
        && receiver.iter().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'\\' | 0x80..))
}

fn related_declarations(codebase: &CodebaseMetadata, method: MethodIdentifier) -> Vec<(Span, Relation)> {
    let name = method.get_method_name();
    let Some(class) = codebase.get_class_like_by_name(method.get_class_name()) else { return Vec::new() };
    let Some(metadata) = codebase
        .get_method_by_id(&method)
        .and_then(|method| method.method_metadata.as_ref())
        .filter(|method| !method.is_constructor && !method.visibility.is_private())
    else {
        return Vec::new();
    };
    let overridden = class
        .overridden_method_ids
        .get(&name)
        .into_iter()
        .flat_map(|parents| parents.values())
        .map(|parent| (*parent, Relation::Overridden(class.name)));
    let implementations = codebase
        .all_class_like_descendants
        .get(&class.name)
        .filter(|_| metadata.is_abstract)
        .into_iter()
        .flatten()
        .map(|child| {
            let declaring = codebase.get_declaring_method_identifier(&MethodIdentifier::new(*child, name));
            (declaring, Relation::Implementation(class.name))
        });
    overridden
        .chain(implementations)
        .filter_map(|(method, relation)| Some((method_name_span(codebase.get_method_by_id(&method)?)?, relation)))
        .collect()
}

impl Server {
    pub fn get_references(&mut self, file_id: FileId, offset: u32, include_declaration: bool) -> Vec<SymbolLocation> {
        let mut targets = Vec::new();
        if let Some(span) = declared_member_at(self, file_id, offset) {
            targets.push(span);
        }
        let mut selected: Vec<_> = declared_method_at(self, file_id, offset).into_iter().collect();
        if let Some(editor) = self.editor_file(file_id) {
            let methods = methods_at(&editor, offset);
            targets.extend(methods.iter().filter_map(|method| method.declaration));
            selected.extend(methods.iter().filter(|method| !method.magic).map(|method| method.method));
            targets.extend(members_at(&editor, offset).iter().filter_map(|member| member.declaration));
        }
        if !targets.is_empty() {
            let mut locations = Vec::new();
            if include_declaration {
                locations.extend(targets.iter().copied().map(SymbolLocation::from));
            }
            let mut related: HashMap<Span, Vec<Relation>> = HashMap::default();
            for method in selected {
                for (span, relation) in related_declarations(self.codebase(), method) {
                    let relations = related.entry(span).or_default();
                    if !relations.contains(&relation) {
                        relations.push(relation);
                    }
                }
            }
            let reached: Vec<_> = targets.iter().chain(related.keys()).copied().collect();
            let implicit = ImplicitCalls::of(self.database(), &reached);
            let files: Vec<_> = self.database().files_with_type(FileType::Host).collect();
            for file in files {
                let Some(editor) = self.editor_file(file.id) else { continue };
                if !implicit.is_empty()
                    && let Some(analysis) = self.file_analysis_for(file.id)
                {
                    locations.extend(
                        implicit
                            .ranges(self.codebase(), &file, &analysis, Some(&editor), &reached, false)
                            .map(|range| SymbolLocation { file: file.id, range }),
                    );
                }
                let codebase = self.codebase();
                let is_related = |row: &MethodReference, span: &Span| {
                    related
                        .get(span)
                        .is_some_and(|found| found.iter().any(|it| it.includes(codebase, &file.contents, row)))
                };
                let methods = editor.methods.iter().filter(|row| {
                    row.declaration.is_some_and(|span| targets.contains(&span) || is_related(row, &span))
                });
                let members =
                    editor.members.iter().filter(|row| row.declaration.is_some_and(|span| targets.contains(&span)));
                locations.extend(
                    methods
                        .map(|row| row.selector_span)
                        .chain(members.map(|row| row.selector_span))
                        .map(|range| SymbolLocation { file: file.id, range: range.into() }),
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
