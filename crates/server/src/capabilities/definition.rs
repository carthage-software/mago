use mago_database::DatabaseReader;
use mago_database::file::FileId;

use crate::Server;
use crate::domain::Range;
use crate::domain::SymbolLocation;
use crate::semantic_index::SymbolKind;
use crate::symbol_resolution::{
    constant_name_span, declared_member_at, keyword_class_at, members_at, methods_at, resolved_symbol_name, same_name,
};

impl Server {
    pub fn get_definitions(&mut self, file_id: FileId, offset: u32) -> Vec<SymbolLocation> {
        if let Some(span) = declared_member_at(self, file_id, offset) {
            return vec![SymbolLocation::from(span)];
        }
        if let Some(editor) = self.editor_file(file_id) {
            let mut locations: Vec<_> = methods_at(&editor, offset)
                .iter()
                .filter_map(|method| method.declaration)
                .map(SymbolLocation::from)
                .collect();
            locations.extend(
                members_at(&editor, offset).iter().filter_map(|member| member.declaration.map(SymbolLocation::from)),
            );
            locations.sort_unstable();
            locations.dedup();
            if !locations.is_empty() {
                return locations;
            }
        }
        let Some(analysis) = self.file_analysis_for(file_id) else { return Vec::new() };
        let index = analysis.semantic();
        let Some(occurrence) = index.at_offset(offset) else {
            let keyword = self.database().get(&file_id).ok().and_then(|file| {
                let tokens = self.lex(&file);
                keyword_class_at(self.codebase(), &file, &analysis, &tokens, offset).map(|(class, _)| class.name)
            });
            let class = keyword
                .or_else(|| crate::capabilities::rename::phpdoc_class_at(self, file_id, offset).map(|(name, _)| name))
                .and_then(|name| self.codebase().get_class_like(name.as_bytes()))
                .map(|meta| meta.name_span.unwrap_or(meta.span));
            let spans = match class {
                Some(span) => vec![span],
                None => crate::capabilities::rename::named_argument_declarations(self, file_id, offset),
            };
            let mut locations: Vec<_> = spans.into_iter().map(SymbolLocation::from).collect();
            locations.dedup();
            return locations;
        };
        let symbol = &index.symbols[occurrence.symbol as usize];
        if symbol.kind == SymbolKind::Variable {
            return index
                .occurrences
                .iter()
                .filter(|entry| entry.symbol == occurrence.symbol && entry.declaration)
                .map(|entry| SymbolLocation { file: file_id, range: entry.range })
                .collect();
        }
        let Ok(file) = self.database().get(&file_id) else { return Vec::new() };
        let name = resolved_symbol_name(self.codebase(), &file.contents, index, occurrence);
        let span = match symbol.kind {
            SymbolKind::ClassLike => {
                self.codebase().get_class_like(name).map(|meta| meta.name_span.unwrap_or(meta.span))
            }
            SymbolKind::Function => self.codebase().get_function(name).map(|meta| meta.name_span.unwrap_or(meta.span)),
            SymbolKind::Constant => {
                self.codebase().get_constant(name).map(|meta| constant_name_span(self.database(), meta))
            }
            _ => None,
        };
        let Some(span) = span else { return Vec::new() };
        let target = self.file_analysis_for(span.file_id);
        let range = target
            .as_ref()
            .and_then(|target| {
                target.semantic().occurrences.iter().find(|entry| {
                    let candidate = &target.semantic().symbols[entry.symbol as usize];
                    entry.declaration && candidate.kind == symbol.kind && same_name(symbol.kind, &candidate.name, name)
                })
            })
            .map_or(Range::from(span), |entry| entry.selection_range);
        vec![SymbolLocation { file: span.file_id, range }]
    }
}
