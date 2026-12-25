use std::sync::Arc;

use mago_allocator::LocalArena;
use mago_database::file::File as MagoFile;
use mago_linter::Linter;
use mago_names::resolver::NameResolver;
use mago_names::scope::NamespaceScope;
use mago_reporting::Issue;
use mago_reporting::IssueCollection;
use mago_semantics::SemanticsChecker;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::*;
use mago_syntax::parser::parse_file_borrowed_with_settings;
use mago_syntax::walker::Walker;
use mago_syntax::walker::walk_program;

use crate::call_analysis::CallSite;
use crate::doc_names::DocName;
use crate::domain::DocumentSymbolItem;
use crate::domain::FoldKind;
use crate::domain::FoldRange;
use crate::guard::GuardContext;
use crate::linter::LinterContext;
use crate::resolved_names::ResolvedNames;
use crate::semantic_index::SemanticIndex;

pub(crate) mod cache;

pub struct FileAnalysis {
    pub document_symbols: Vec<DocumentSymbolItem>,
    pub lint_issues: IssueCollection,
    pub guard_issues: IssueCollection,
    pub fold_ranges: Vec<FoldRange>,
    /// Statement and block-like spans, sorted by start.
    pub node_spans: Vec<(u32, u32)>,
    pub expression_spans: Box<[(u32, u32)]>,
    /// Actual calls; creating a first-class callable does not invoke it.
    pub(crate) calls: Box<[CallSite]>,
    pub(crate) resolved: ResolvedNames,
    semantic: SemanticIndex,
    pub(crate) doc_names: Box<[DocName]>,
    /// Import scopes sorted by start offset, each covering `[start, end)`.
    scopes: Vec<(u32, u32, NamespaceScope)>,
}

impl FileAnalysis {
    #[must_use]
    pub fn semantic(&self) -> &SemanticIndex {
        &self.semantic
    }

    #[must_use]
    pub fn scope_at(&self, offset: u32) -> NamespaceScope {
        self.scopes
            .iter()
            .find(|(start, end, _)| *start <= offset && offset < *end)
            .map(|(_, _, scope)| scope.clone())
            .unwrap_or_default()
    }
}

/// Each entry covers `[start, end)`.
fn collect_scopes(program: &Program<'_>, file_size: u32) -> Vec<(u32, u32, NamespaceScope)> {
    let mut out = Vec::new();
    let mut global = NamespaceScope::global();
    let mut saw_namespace = false;

    for statement in program.statements.iter() {
        match statement {
            Statement::Namespace(namespace) => {
                saw_namespace = true;
                let mut scope = match &namespace.name {
                    Some(name) => NamespaceScope::for_namespace(name.value().to_vec()),
                    None => NamespaceScope::global(),
                };
                for inner in namespace.statements().iter() {
                    if let Statement::Use(r#use) = inner {
                        scope.populate_from_use(r#use);
                    }
                }
                let span = namespace.span();
                out.push((span.start.offset, span.end.offset, scope));
            }
            Statement::Use(r#use) => global.populate_from_use(r#use),
            _ => {}
        }
    }

    if !saw_namespace {
        out.push((0, file_size, global));
    }

    out.sort_by_key(|(start, _, _)| *start);
    out
}

/// Set `with_semantics` only for files without analysis; otherwise semantic issues appear twice.
#[must_use]
pub fn build(
    file: &MagoFile,
    linter_ctx: &LinterContext,
    guard: Option<&GuardContext>,
    with_semantics: bool,
) -> FileAnalysis {
    let arena = LocalArena::new();
    let program = parse_file_borrowed_with_settings(&arena, file, linter_ctx.parser_settings);
    let resolved = NameResolver::new(&arena).resolve(program);
    let scopes = collect_scopes(program, file.size);

    let mut lint_issues = IssueCollection::new();
    if file.file_type.is_host() && with_semantics {
        lint_issues.extend(program.errors.iter().map(Issue::from));
        let checker = SemanticsChecker::new(linter_ctx.settings.php_version);
        lint_issues.extend(checker.check(file, program, &resolved));
    }
    if let Some(registry) = linter_ctx.registry_for(file) {
        let linter = Linter::from_registry(&arena, Arc::clone(registry), linter_ctx.settings.php_version);
        let external = linter_ctx.external.as_ref().filter(|_| linter_ctx.external_failure.get().is_none());
        let issues = external.and_then(|external| {
            let lint = || linter.lint_with_external(file, program, &resolved, external);
            // The next request starts a worker again if this one killed it.
            lint().or_else(|_| lint()).map_err(|error| linter_ctx.external_failure.set(error)).ok()
        });
        lint_issues.extend(issues.unwrap_or_else(|| linter.lint(file, program, &resolved)));
    }
    let guard_issues = guard.map(|guard| guard.check(&arena, file, program, &resolved)).unwrap_or_default();

    let mut span_ctx = SpanCollectCtx {
        fold_ranges: Vec::new(),
        node_ranges: Vec::new(),
        expression_ranges: Vec::new(),
        calls: Vec::new(),
        file,
    };
    walk_program(&SpanCollector, program, &mut span_ctx);
    for trivia in program.trivia.iter().filter(|trivia| trivia.kind.is_block_comment()) {
        push_fold(file, trivia.span, Some(FoldKind::Comment), &mut span_ctx.fold_ranges);
    }
    span_ctx.node_ranges.sort_unstable();
    span_ctx.node_ranges.dedup();
    span_ctx.expression_ranges.sort_unstable();
    span_ctx.expression_ranges.dedup();
    span_ctx.calls.sort_unstable_by_key(|call| call.selection.start);

    let semantic = crate::semantic_index::build(program, &resolved, file.contents.as_ref());
    FileAnalysis {
        document_symbols: crate::capabilities::document_symbol::collect(program),
        lint_issues,
        guard_issues,
        fold_ranges: span_ctx.fold_ranges,
        node_spans: span_ctx.node_ranges,
        expression_spans: span_ctx.expression_ranges.into_boxed_slice(),
        calls: span_ctx.calls.into_boxed_slice(),
        resolved: ResolvedNames::from(&resolved),
        doc_names: crate::doc_names::collect(program, &semantic.imports, &scopes),
        semantic,
        scopes,
    }
}

struct SpanCollectCtx<'file> {
    fold_ranges: Vec<FoldRange>,
    node_ranges: Vec<(u32, u32)>,
    expression_ranges: Vec<(u32, u32)>,
    calls: Vec<CallSite>,
    file: &'file MagoFile,
}

impl SpanCollectCtx<'_> {
    fn node(&mut self, span: Span) {
        self.node_ranges.push((span.start.offset, span.end.offset));
    }

    fn fold(&mut self, span: Span) {
        push_fold(self.file, span, None, &mut self.fold_ranges);
    }

    fn block(&mut self, span: Span) {
        self.node(span);
        self.fold(span);
    }
}

struct SpanCollector;

macro_rules! record {
    ($($walk:ident($type:ident) |$node:ident, $context:ident| $record:expr;)*) => {
        $(fn $walk(&self, $node: &'arena $type<'arena>, $context: &mut SpanCollectCtx<'_>) {
            $record;
        })*
    };
}

impl<'arena> Walker<'arena, 'arena, SpanCollectCtx<'_>> for SpanCollector {
    fn walk_in_expression(&self, n: &'arena Expression<'arena>, c: &mut SpanCollectCtx<'_>) {
        if let Some(call) = CallSite::from_expression(n) {
            c.calls.push(call);
        }
        // A call's identifier selects the call result; class names use resolved names.
        if !matches!(n, Expression::Identifier(_)) {
            c.expression_ranges.push((n.start_offset(), n.end_offset()));
        }
    }

    record! {
        walk_in_statement(Statement) |n, c| c.node(n.span());
        walk_in_namespace(Namespace) |n, c| c.node(n.span());
        walk_in_function(Function) |n, c| c.node(n.span());
        walk_in_method(Method) |n, c| c.node(n.span());
        walk_in_closure(Closure) |n, c| c.node(n.span());
        walk_in_if(If) |n, c| c.node(n.span());
        walk_in_try(Try) |n, c| c.node(n.span());
        walk_in_block(Block) |n, c| c.block(n.span());
        walk_in_match(Match) |n, c| c.block(n.span());
        walk_in_switch(Switch) |n, c| c.block(n.span());
        walk_in_attribute_list(AttributeList) |n, c| c.fold(n.span());
        walk_in_class(Class) |n, c| { c.node(n.span()); c.fold(n.left_brace.join(n.right_brace)) };
        walk_in_interface(Interface) |n, c| { c.node(n.span()); c.fold(n.left_brace.join(n.right_brace)) };
        walk_in_trait(Trait) |n, c| { c.node(n.span()); c.fold(n.left_brace.join(n.right_brace)) };
        walk_in_enum(Enum) |n, c| { c.node(n.span()); c.fold(n.left_brace.join(n.right_brace)) };
    }
}

fn push_fold(file: &MagoFile, span: Span, kind: Option<FoldKind>, folds: &mut Vec<FoldRange>) {
    if file.line_number(span.end.offset) > file.line_number(span.start.offset) {
        folds.push(FoldRange { range: span.into(), kind });
    }
}
