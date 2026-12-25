use foldhash::HashMap;

use mago_bytes::BytesDisplay;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::symbol::SymbolKind as ClassLikeKind;
use mago_database::file::FileId;
use mago_span::Span;
use mago_syntax::token::Token;
use mago_word::Word;

use crate::matcher::Match;

/// A half-open byte range `[start, end)` into a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Range {
    pub start: u32,
    pub end: u32,
}

impl Range {
    #[must_use]
    pub const fn new(start: u32, end: u32) -> Self {
        Self { start, end }
    }

    #[must_use]
    pub const fn len(&self) -> u32 {
        self.end.saturating_sub(self.start)
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.end <= self.start
    }

    #[must_use]
    pub const fn contains(&self, offset: u32) -> bool {
        self.start <= offset && offset < self.end
    }

    /// Like [`Self::contains`], with the end included.
    pub(crate) const fn touches(&self, offset: u32) -> bool {
        self.start <= offset && offset <= self.end
    }
}

impl From<Span> for Range {
    fn from(span: Span) -> Self {
        Self::new(span.start.offset, span.end.offset)
    }
}

impl From<&Token<'_>> for Range {
    fn from(token: &Token<'_>) -> Self {
        Self::new(token.start.offset, crate::lookup::token_end(token))
    }
}

impl From<(u32, u32)> for Range {
    fn from((start, end): (u32, u32)) -> Self {
        Self::new(start, end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoldKind {
    Comment,
    Region,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SymbolLocation {
    pub file: FileId,
    pub range: Range,
}

impl From<Span> for SymbolLocation {
    fn from(span: Span) -> Self {
        Self { file: span.file_id, range: span.into() }
    }
}

#[derive(Debug, Clone)]
pub struct HoverInfo {
    pub entries: Vec<HoverEntry>,
    pub range: Range,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverEntry {
    /// Namespace for a symbol, or fully qualified class for a member.
    pub scope: Option<String>,
    pub declaration: String,
    pub documentation: Option<SourceDocumentation>,
}

impl HoverEntry {
    #[must_use]
    pub fn for_symbol(name: &[u8], declaration: String) -> Self {
        let scope = name.iter().rposition(|byte| *byte == b'\\').map(|end| BytesDisplay(&name[..end]).to_string());
        Self { scope, declaration, documentation: None }
    }

    #[must_use]
    pub fn in_class(class: &[u8], declaration: String) -> Self {
        Self { scope: Some(BytesDisplay(class).to_string()), declaration, documentation: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceDocumentation {
    pub text: String,
    pub tags: Vec<DocumentationTag>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentationTag {
    pub range: Range,
    pub kind: DocumentationTagKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentationTagKind {
    Parameter { parameter: Option<String>, type_name: Option<String> },
    Returns { type_name: String },
    Throws { type_name: String },
    Deprecated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Information,
    Hint,
}

#[derive(Debug, Clone)]
pub struct DiagnosticData {
    pub file: FileId,
    pub range: Range,
    pub severity: Severity,
    pub code: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct TextReplacement {
    pub range: Range,
    pub new_text: String,
}

#[derive(Debug, Clone)]
pub struct CodeActionItem {
    pub title: String,
    pub kind: CodeActionKind,
    pub edits: HashMap<FileId, Vec<TextReplacement>>,
    pub diagnostic: Option<DiagnosticData>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeActionKind {
    QuickFix,
    RefactorRewrite,
    RefactorExtract,
}

impl CodeActionKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::QuickFix => "quickfix",
            Self::RefactorRewrite => "refactor.rewrite",
            Self::RefactorExtract => "refactor.extract",
        }
    }

    pub(crate) fn requested(self, only: Option<&[&str]>) -> bool {
        only.is_none_or(|kinds| {
            kinds.iter().any(|kind| {
                kind.is_empty()
                    || self.as_str() == *kind
                    || self.as_str().strip_prefix(*kind).is_some_and(|tail| tail.starts_with('.'))
            })
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Snippet,
    Keyword,
    Variable,
    Function,
    Constant,
    Class,
    Interface,
    Enum,
    EnumMember,
    Field,
    Method,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CompletionInsert {
    Text(String),
    Call(String),
    Snippet(String),
}

#[derive(Debug, Clone)]
pub struct CompletionEntry {
    pub label: String,
    pub kind: CompletionKind,
    pub detail: Option<String>,
    pub(crate) detail_source: Option<CompletionDetail>,
    /// Namespace shown beside a class-like name; `\` means the global namespace.
    pub namespace: Option<String>,
    pub documentation: Option<SourceDocumentation>,
    pub(crate) documentation_source: Option<CompletionDocumentation>,
    pub member_alternatives: Option<Box<[CompletionAlternative]>>,
    pub insert: Option<CompletionInsert>,
    /// A byte range to replace with the label (used by variables so the leading
    /// `$` is rewritten); `None` means insert at the cursor.
    pub replace: Option<Range>,
    pub filter_text: Option<String>,
    pub preselect: bool,
    pub deprecated: bool,
}

impl CompletionEntry {
    #[must_use]
    pub fn new(label: String, kind: CompletionKind) -> Self {
        Self {
            label,
            kind,
            detail: None,
            detail_source: None,
            namespace: None,
            documentation: None,
            documentation_source: None,
            member_alternatives: None,
            insert: None,
            replace: None,
            filter_text: None,
            preselect: false,
            deprecated: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompletionAlternative {
    pub description: HoverEntry,
    pub(crate) documentation_source: Option<CompletionDocumentation>,
    pub(crate) detail_source: Option<CompletionDetail>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum CompletionDetail {
    Function { name: Word },
    Method { method: MethodIdentifier, name: Word },
    Property { class: Word, name: Word },
    MagicProperty { class: Word, name: Word },
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum CompletionDocumentation {
    Callable(FunctionLikeIdentifier),
    Declaration(Span),
    DeclarationName(Span),
    Parameter { callable: FunctionLikeIdentifier, name: Word },
    Property { class: Word, name: Word },
    MagicProperty { class: Word, name: Word },
}

#[derive(Debug, Clone, Default)]
pub struct CompletionList {
    pub items: Vec<CompletionEntry>,
    pub is_incomplete: bool,
}

#[derive(Debug, Clone)]
pub struct FormattedDocument {
    pub new_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Class,
    Interface,
    Trait,
    Enum,
    Function,
    Constant,
    Namespace,
    Method,
    Constructor,
    Property,
    EnumMember,
}

impl From<ClassLikeKind> for SymbolKind {
    fn from(kind: ClassLikeKind) -> Self {
        match kind {
            ClassLikeKind::Class => Self::Class,
            ClassLikeKind::Interface => Self::Interface,
            ClassLikeKind::Trait => Self::Trait,
            ClassLikeKind::Enum => Self::Enum,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DocumentSymbolItem {
    pub name: String,
    pub kind: SymbolKind,
    pub range: Range,
    pub selection_range: Range,
    pub children: Vec<Self>,
}

#[derive(Debug, Clone)]
pub struct WorkspaceSymbolItem {
    /// The symbol's display name; members read `Class::member`.
    pub name: String,
    pub kind: SymbolKind,
    pub location: SymbolLocation,
    pub container: Option<String>,
    pub rank: SymbolRank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SymbolRank {
    pub(crate) weak: bool,
    pub(crate) library: bool,
    pub(crate) test: bool,
    pub(crate) partial_qualifier: bool,
    pub(crate) matched: Match,
    pub(crate) kind: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeLensItem {
    pub offset: u32,
    pub from_end: u32,
    pub kind: CodeLensKind,
    /// The declared name as the semantic index keys it.
    pub name: Vec<u8>,
    /// Rank of the declaration among the file's declarations of the same kind and name, in source order.
    pub ordinal: u32,
    pub siblings: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeLensKind {
    ClassLike,
    Function,
    Constant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    Parameter,
    Type,
}

#[derive(Debug, Clone)]
pub struct InlayHintItem {
    pub offset: u32,
    pub label: String,
    pub kind: HintKind,
}

#[derive(Debug, Clone)]
pub struct SelectionRangeItem {
    pub ranges: Vec<Range>,
}

#[derive(Debug, Clone)]
pub struct DocumentLinkItem {
    pub range: Range,
    pub target: SymbolLocation,
    pub tooltip: String,
}

#[derive(Debug, Clone)]
pub struct SignatureInfo {
    pub documentation: Option<SourceDocumentation>,
    pub label: String,
    /// `(start, end)` byte ranges of each parameter within `label`.
    pub parameters: Vec<Range>,
    pub active_parameter: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FoldRange {
    pub range: Range,
    pub kind: Option<FoldKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenameRefusal {
    pub reason: RefusalReason,
    pub location: Option<SymbolLocation>,
}

impl RenameRefusal {
    #[must_use]
    pub const fn new(reason: RefusalReason) -> Self {
        Self { reason, location: None }
    }

    #[must_use]
    pub const fn at(reason: RefusalReason, file: FileId, range: Range) -> Self {
        Self { reason, location: Some(SymbolLocation { file, range }) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusalReason {
    NoSymbol,
    Namespace {
        import: bool,
    },
    NamespaceSegment,
    InvalidName(NameProblem),
    ReadOnly,
    Builtin,
    /// PHP generates the method for an enum that the rename would affect.
    EnumMethod,
    External,
    Undeclared,
    MagicMethod,
    /// A use goes through a magic method or virtual property.
    Magic,
    Dynamic,
    Unresolved,
    /// A use may also reach a member outside the renamed family.
    SharedTarget,
    /// An affected class depends on this undeclared name, spelled as written for a direct ancestor.
    IncompleteHierarchy(Word),
    NameTaken,
    BindingTaken,
    AliasTaken,
    NamedArgTaken,
    /// The new name would change what another reference resolves to.
    Capture,
    /// A string may name the symbol at runtime; `proposed` marks a match of the new name.
    StringReference {
        proposed: bool,
    },
    /// The import is also used as a namespace prefix.
    ImportPrefix,
    /// A construct such as `compact()`, `extract()` or `$$name` uses variables by name at runtime.
    RuntimeVariables,
    /// The variable is the implicit `$value` parameter of a `set` hook.
    ImplicitParameter,
    /// A runtime call such as `define()` or `class_alias()` declares the name from a string.
    RuntimeDeclaration,
    TraitAdaptation,
    Doc(DocProblem),
    /// Member uses in this file have no analysis results.
    AnalysisDisabled,
    /// Derived data no longer matches the source.
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    NotIdentifier,
    Keyword,
    ReservedType,
    ReservedVariable,
    ReservedMethodName,
    ReservedConstant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocProblem {
    /// The comment does not parse, and it mentions an affected name.
    Unparsed,
    /// The name may be bound by a template or type alias.
    Template,
    /// The edit would change which class the name resolves to.
    Capture,
}
