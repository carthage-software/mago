use foldhash::HashSet;
use mago_allocator::LocalArena;
use mago_names::kind::NameKind as ResolutionKind;
use mago_names::scope::NamespaceScope;
use mago_orchestrator::local;
use mago_phpdoc_syntax::cst::{Document, TagValue};
use mago_syntax::cst::{Program, TriviaKind};

use crate::Range;
use crate::capabilities::rename::phpdoc::{NameKind, names};
use crate::semantic_index::{ImportBinding, SymbolKind};
use crate::symbol_resolution::short_name;

#[derive(Debug)]
pub(crate) struct DocName {
    pub range: Range,
    pub selection_range: Range,
    /// The resolved class name in lower case.
    pub name: Box<[u8]>,
    pub import: Option<u32>,
    /// The first part of a name that an import resolves, such as `B` in `B\Thing`.
    pub alias_range: Option<Range>,
    /// The file declares a template or type alias with this name, which may stand here instead.
    pub shadowed: bool,
}

pub(crate) fn collect(
    program: &Program<'_>,
    imports: &[ImportBinding],
    scopes: &[(u32, u32, NamespaceScope)],
) -> Box<[DocName]> {
    let arena = LocalArena::new();
    let global = NamespaceScope::default();
    let mut declared = HashSet::default();
    let mut used = Vec::new();
    for comment in program
        .trivia
        .iter()
        .filter(|trivia| trivia.kind == TriviaKind::DocBlockComment && trivia.value.contains(&b'@'))
    {
        let document = local::parse_phpdoc_without_trivia(&arena, comment.value, comment.span);
        declare(&document, &mut declared);
        let start = comment.span.start.offset;
        let scope = scopes.iter().find(|(from, to, _)| (*from..*to).contains(&start)).map_or(&global, |entry| &entry.2);
        used.extend(
            names(&document, comment.value)
                .names
                .into_iter()
                .filter(|name| !matches!(name.kind, NameKind::Variable))
                .map(|name| (name.identifier, scope)),
        );
    }
    let mut found: Vec<_> = used
        .into_iter()
        .map(|(identifier, scope)| {
            let (start, end) = (identifier.span.start.offset, identifier.span.end.offset);
            let first = identifier.value.split(|byte| *byte == b'\\').next().unwrap_or_default();
            let last = short_name(identifier.value);
            let import = imports.iter().position(|binding| {
                binding.kind == SymbolKind::ClassLike
                    && binding.namespace_range.contains(start)
                    && binding.alias.eq_ignore_ascii_case(first)
            });
            DocName {
                range: Range::new(start, end),
                selection_range: Range::new(end - last.len() as u32, end),
                name: scope.resolve_str(ResolutionKind::Default, identifier.value).0.to_ascii_lowercase().into(),
                import: import.map(|id| id as u32),
                alias_range: import.map(|_| Range::new(start, start + first.len() as u32)),
                shadowed: declared.contains(identifier.value),
            }
        })
        .collect();
    found.sort_unstable_by_key(|name| name.range);
    found.dedup_by_key(|name| name.range);
    found.into_boxed_slice()
}

fn declare<'arena>(document: &Document<'arena>, declared: &mut HashSet<&'arena [u8]>) {
    for tag in document.tags() {
        match tag.value {
            TagValue::Template(template) => declared.extend([template.name.value]),
            TagValue::TypeAlias(alias) => {
                declared.extend([alias.alias.value]);
                declared.extend(
                    alias
                        .templates
                        .into_iter()
                        .flat_map(|list| list.entries.iter())
                        .map(|entry| entry.template.name.value),
                );
            }
            TagValue::TypeAliasImport(import) => {
                declared.extend([import.imported_as.map_or(import.imported_alias, |renamed| renamed.local).value]);
            }
            TagValue::Method(method) => declared.extend(
                method
                    .templates
                    .into_iter()
                    .flat_map(|list| list.entries.iter())
                    .map(|entry| entry.template.name.value),
            ),
            _ => {}
        }
    }
}
