use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::AtomicU64;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::Ordering::Relaxed;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use foldhash::HashMap;
use foldhash::HashSet;
use rayon::prelude::*;

use mago_allocator::LocalArena;
use mago_analyzer::Analyzer;
use mago_analyzer::analysis_result::AnalysisResult;
use mago_analyzer::analysis_result::LateSymbolReferenceIssueReconciler;
use mago_analyzer::artifacts::AnalysisArtifacts;
use mago_analyzer::artifacts::editor::EditorFileData;
use mago_analyzer::external::AFTER_FILE_ANALYSIS_BATCH_SIZE;
use mago_analyzer::external::CodebaseScanFile;
use mago_analyzer::external::CodebaseScanPlan;
use mago_analyzer::external::FileAnalysisSnapshot;
use mago_analyzer::plugin::PluginRegistry;
use mago_analyzer::settings::Settings;
use mago_codex::diff::CodebaseDiff;
use mago_codex::differ::compute_file_diff;
use mago_codex::metadata::CodebaseEntryKeys;
use mago_codex::metadata::CodebaseEntrySpans;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::populator::populate_codebase;
use mago_codex::populator::populate_codebase_after_body_edit;
use mago_codex::populator::populate_codebase_targeted;
use mago_codex::reference::SymbolReferences;
use mago_codex::scanner::scan_program;
use mago_codex::signature_builder;
use mago_collector::DeferredPragmas;
use mago_database::DatabaseReader;
use mago_database::ReadDatabase;
use mago_database::file::File;
use mago_database::file::FileId;
use mago_database::file::FileType;
use mago_names::resolver::NameResolver;
use mago_reporting::Issue;
use mago_reporting::IssueCollection;
use mago_semantics::SemanticsChecker;
use mago_span::Span;
use mago_syntax::parser::parse_file_with_settings;
use mago_syntax::settings::ParserSettings;
use mago_word::Word;
use mago_word::WordSet;

use crate::error::OrchestratorError;
use crate::service::issue_reconciliation::DeferredIssueReconciler;
use crate::service::moved_issues::follow_edits;

/// Per-file cached state for incremental analysis.
#[derive(Debug, Clone)]
struct FileState {
    content_hash: u64,
    entry_keys: CodebaseEntryKeys,
    unreconciled_analysis_issues: Arc<IssueCollection>,
    analysis_issues: Arc<IssueCollection>,
    codebase_issues: Arc<IssueCollection>,
    deferred_pragmas: Option<DeferredPragmas>,
    late_symbol_references: SymbolReferences,
}

struct SelectiveAnalysisOutput {
    result: AnalysisResult,
    native_symbol_references: Option<SymbolReferences>,
    external_symbol_references: SymbolReferences,
    late_symbol_references: SymbolReferences,
    late_symbol_references_by_file: HashMap<FileId, SymbolReferences>,
    per_file_issues: HashMap<FileId, IssueCollection>,
    per_file_pragmas: HashMap<FileId, DeferredPragmas>,
    snapshots: Vec<Arc<FileAnalysisSnapshot>>,
    editor_files: HashMap<FileId, Arc<EditorFileData>>,
    codebase_issues: IssueCollection,
    project_hook_issues: Option<IssueCollection>,
}

/// A self-contained incremental analysis service.
///
/// This service manages all the state needed for incremental analysis:
///
/// - Base codebase (prelude/builtins only)
/// - Current fully-populated codebase
/// - File content hashes and cached per-file scan results
/// - Symbol reference graph
/// - Incremental diff/invalidation state
///
/// It provides two analysis modes:
///
/// - [`analyze()`](Self::analyze): Full analysis from scratch (used for initial run)
/// - [`analyze_incremental()`](Self::analyze_incremental): Incremental analysis that only re-scans changed files and skips analysis of unchanged symbols
pub struct IncrementalAnalysisService {
    database: ReadDatabase,
    codebase: CodebaseMetadata,
    symbol_references: Option<SymbolReferences>,
    native_symbol_references: SymbolReferences,
    external_symbol_references: SymbolReferences,
    late_symbol_references: SymbolReferences,
    base_codebase: Arc<CodebaseMetadata>,
    base_symbol_references: Arc<SymbolReferences>,
    settings: Settings,
    parser_settings: ParserSettings,
    file_states: HashMap<FileId, FileState>,
    plugin_registry: Arc<PluginRegistry>,
    initialized: bool,
    scan_only: bool,
    needs_full_rebuild: bool,
    codebase_issues: Arc<IssueCollection>,
    lifecycle_issues: Arc<IssueCollection>,
    defer_project_hooks: bool,
    project_hooks_pending: bool,
    project_hook_issues: IssueCollection,
    analysis_snapshots: HashMap<FileId, Arc<FileAnalysisSnapshot>>,
    editor_artifacts: bool,
    editor_files: HashMap<FileId, Arc<EditorFileData>>,
    codebase_scan_plan: Option<Arc<CodebaseScanPlan>>,
    codebase_scan_files: HashMap<FileId, CodebaseScanFile>,
}

impl std::fmt::Debug for IncrementalAnalysisService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IncrementalAnalysisService")
            .field("database", &"<ReadDatabase>")
            .field("codebase", &"<CodebaseMetadata>")
            .field("symbol_references", &"<SymbolReferences>")
            .field("native_symbol_references", &"<SymbolReferences>")
            .field("external_symbol_references", &"<SymbolReferences>")
            .field("late_symbol_references", &"<SymbolReferences>")
            .field("base_codebase", &"<Arc<CodebaseMetadata>>")
            .field("base_symbol_references", &"<Arc<SymbolReferences>>")
            .field("settings", &self.settings)
            .field("parser_settings", &self.parser_settings)
            .field("file_states", &format_args!("{} tracked files", self.file_states.len()))
            .field("plugin_registry", &"<Arc<PluginRegistry>>")
            .field("initialized", &self.initialized)
            .field("scan_only", &self.scan_only)
            .field("needs_full_rebuild", &self.needs_full_rebuild)
            .field("codebase_issues", &self.codebase_issues.len())
            .field("lifecycle_issues", &self.lifecycle_issues.len())
            .field("defer_project_hooks", &self.defer_project_hooks)
            .field("project_hooks_pending", &self.project_hooks_pending)
            .field("project_hook_issues", &self.project_hook_issues.len())
            .field("analysis_snapshots", &self.analysis_snapshots.len())
            .field("editor_files", &self.editor_files.len())
            .field("editor_artifacts", &self.editor_artifacts)
            .field("codebase_scan_plan", &self.codebase_scan_plan.is_some())
            .field("codebase_scan_files", &self.codebase_scan_files.len())
            .finish()
    }
}

impl IncrementalAnalysisService {
    /// Creates a new incremental analysis service with the given database, base codebase, and settings.
    ///
    /// The provided `codebase` and `symbol_references` should contain only prelude/builtin
    /// data (no user symbols). They will be used as the base for every analysis run.
    ///
    /// # Arguments
    ///
    /// * `database` - Read-only file database
    /// * `codebase` - Base codebase metadata (prelude only)
    /// * `symbol_references` - Base symbol references (prelude only)
    /// * `settings` - Analyzer settings
    /// * `parser_settings` - Parser settings
    /// * `plugin_registry` - Analyzer plugin registry
    #[must_use]
    pub fn new(
        database: ReadDatabase,
        codebase: CodebaseMetadata,
        symbol_references: SymbolReferences,
        settings: Settings,
        parser_settings: ParserSettings,
        plugin_registry: Arc<PluginRegistry>,
    ) -> Self {
        let base_codebase = Arc::new(codebase.clone());
        let base_symbol_references = Arc::new(symbol_references.clone());
        Self {
            database,
            codebase,
            symbol_references: None,
            native_symbol_references: symbol_references,
            external_symbol_references: SymbolReferences::new(),
            late_symbol_references: SymbolReferences::new(),
            base_codebase,
            base_symbol_references,
            settings,
            parser_settings,
            file_states: HashMap::default(),
            plugin_registry,
            initialized: false,
            scan_only: false,
            needs_full_rebuild: false,
            codebase_issues: Arc::default(),
            lifecycle_issues: Arc::default(),
            defer_project_hooks: false,
            project_hooks_pending: false,
            project_hook_issues: IssueCollection::new(),
            analysis_snapshots: HashMap::default(),
            editor_artifacts: false,
            editor_files: HashMap::default(),
            codebase_scan_plan: None,
            codebase_scan_files: HashMap::default(),
        }
    }

    /// Updates the database for a new analysis run.
    ///
    /// Call this before [`analyze_incremental()`](Self::analyze_incremental) with the
    /// updated database that reflects file changes.
    pub fn update_database(&mut self, database: ReadDatabase) {
        if self.defer_project_hooks {
            follow_edits(&mut self.project_hook_issues, &self.database, &database);
        }
        self.database = database;
    }

    /// Keeps declarations and inheritance current without running body analysis or plugins.
    pub fn set_scan_only(&mut self, scan_only: bool) {
        if self.scan_only != scan_only {
            self.scan_only = scan_only;
            self.needs_full_rebuild |= self.initialized;
            self.editor_files.clear();
            self.analysis_snapshots.clear();
        }
    }

    /// Replaces the analyzer plugins. The next run analyzes everything again.
    pub fn set_plugin_registry(&mut self, plugin_registry: Arc<PluginRegistry>) {
        self.plugin_registry = plugin_registry;
        self.needs_full_rebuild |= self.initialized;
    }

    pub fn set_defer_project_hooks(&mut self, defer: bool) {
        self.defer_project_hooks = defer;
    }

    #[must_use]
    pub fn has_deferred_project_hooks(&self) -> bool {
        self.project_hooks_pending
    }

    /// Enables editor data capture. Enabling it after analysis rebuilds data on the next run.
    pub fn set_editor_artifacts(&mut self, enabled: bool) {
        if self.editor_artifacts != enabled {
            self.editor_artifacts = enabled;
            self.needs_full_rebuild |= enabled && self.initialized;
            self.editor_files.clear();
        }
    }

    /// Returns editor data from the last completed analysis of this file.
    #[must_use]
    pub fn editor_file(&self, file_id: FileId) -> Option<&Arc<EditorFileData>> {
        self.editor_files.get(&file_id)
    }

    /// Returns whether the service holds a completed analysis. A failed update clears it.
    #[must_use]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns a reference to the current codebase metadata.
    #[must_use]
    pub fn codebase(&self) -> &CodebaseMetadata {
        &self.codebase
    }

    /// Returns a reference to the current symbol references.
    #[must_use]
    pub fn symbol_references(&self) -> &SymbolReferences {
        self.symbol_references.as_ref().unwrap_or(&self.native_symbol_references)
    }

    fn replace_references(&mut self, result: &mut AnalysisResult, native: Option<SymbolReferences>) {
        let references = std::mem::take(&mut result.symbol_references);
        match native {
            Some(native) => {
                self.native_symbol_references = native;
                self.symbol_references = Some(references);
            }
            None => {
                self.native_symbol_references = references;
                self.symbol_references = None;
            }
        }
    }

    /// Returns a reference to the current database.
    #[must_use]
    pub fn database(&self) -> &ReadDatabase {
        &self.database
    }

    /// Reconstructs the full issue list from cached per-file issues and codebase-level issues.
    ///
    /// Returns `None` if no analysis has been run yet.
    #[must_use]
    pub fn last_issues(&self) -> Option<IssueCollection> {
        if !self.initialized {
            return None;
        }

        Some(self.collect_all_issues())
    }

    /// Borrows all cached issues from the last analysis.
    pub fn issue_collections(&self) -> impl Iterator<Item = &IssueCollection> + '_ {
        self.shared_issue_collections().map(|(_, _, issues)| issues.as_ref())
    }

    /// Shares immutable issue sets so clients can skip unchanged diagnostics.
    /// The key is the owning file (or workspace), followed by whether these are codebase issues.
    pub fn shared_issue_collections(&self) -> impl Iterator<Item = (Option<FileId>, bool, &Arc<IssueCollection>)> + '_ {
        [(None, true, &self.codebase_issues), (None, false, &self.lifecycle_issues)].into_iter().chain(
            self.file_states.iter().flat_map(|(&file, state)| {
                [(Some(file), false, &state.analysis_issues), (Some(file), true, &state.codebase_issues)]
            }),
        )
    }

    /// Returns cached per-file diagnostics for a specific file.
    ///
    /// This returns the issues from the last completed analysis run for the given file,
    /// without re-analyzing. Returns `None` if the file is not tracked or no analysis
    /// has been run yet.
    #[must_use]
    pub fn get_file_diagnostics(&self, file_id: &FileId) -> Option<&IssueCollection> {
        self.file_states.get(file_id).map(|state| state.analysis_issues.as_ref())
    }

    /// Returns the number of tracked source files.
    #[must_use]
    pub fn tracked_file_count(&self) -> usize {
        self.file_states.len()
    }

    /// Merges `new_file_scans` into `merged_codebase` and re-applies patches so member
    /// updates survive the remove/re-add of changed vendor entries.
    /// Returns declaration spans for ownership checks after population.
    ///
    /// The apply pass only runs when at least one patch file is present in `new_file_scans`.
    /// In the incremental body-only path, that is true exactly when a vendor file changed
    /// this round (the `any_vendor_changed` force-rescan adds every patch into
    /// `changed_files`) or when a patch file's content itself changed (handled by a full
    /// reanalyze). When neither happens, the merged codebase already has every patch's
    /// contributions from a previous round; re-running the pass would only regenerate
    /// validation diagnostics that already live in `file_states` and let them accumulate.
    fn apply_scan_results(
        &self,
        merged_codebase: &mut CodebaseMetadata,
        new_file_scans: Vec<(FileId, CodebaseMetadata)>,
    ) -> Vec<(FileId, CodebaseEntrySpans)> {
        let mut has_patch_in_scans = false;
        let mut entry_spans = Vec::with_capacity(new_file_scans.len());
        for (fid, codebase) in new_file_scans {
            entry_spans.push((fid, codebase.entry_spans()));
            merged_codebase.extend(codebase);
            if !has_patch_in_scans && self.database.get(&fid).is_ok_and(|f| f.file_type.is_patch()) {
                has_patch_in_scans = true;
            }
        }
        if has_patch_in_scans {
            merged_codebase.apply_patches_pass();
        }

        entry_spans
    }

    /// Distributes codebase-level issues into per-file caches based on their primary annotation's file ID.
    ///
    /// Issues that cannot be attributed to a tracked file (no primary annotation, zero file ID,
    /// or file not in `file_states`) are stored in `self.codebase_issues` as orphans.
    fn distribute_codebase_issues(&mut self, issues: IssueCollection) {
        for issue in issues {
            let file_id = issue
                .annotations
                .iter()
                .find(|a| a.kind.is_primary())
                .map(|a| a.span.file_id)
                .filter(|fid| !fid.is_zero());

            if let Some(fid) = file_id
                && let Some(state) = self.file_states.get_mut(&fid)
            {
                Arc::make_mut(&mut state.codebase_issues).push(issue);
                continue;
            }

            Arc::make_mut(&mut self.codebase_issues).push(issue);
        }
    }

    /// Assembles the full issue list from codebase-level issues + all per-file cached issues.
    ///
    /// This avoids storing a separate snapshot by reconstructing on demand.
    fn collect_all_issues(&self) -> IssueCollection {
        let mut issues = IssueCollection::default();
        issues.reserve(self.issue_collections().map(IssueCollection::len).sum());
        issues.extend(self.issue_collections().flat_map(IssueCollection::iter).cloned());
        issues
    }

    fn refresh_late_reference_issues(&mut self) {
        if self.late_symbol_references.is_empty() {
            for state in self.file_states.values_mut() {
                state.analysis_issues = Arc::clone(&state.unreconciled_analysis_issues);
            }
            return;
        }

        let references = self.symbol_references.as_ref().unwrap_or(&self.native_symbol_references);
        let reconciler = LateSymbolReferenceIssueReconciler::new(&self.codebase, references);
        for state in self.file_states.values_mut() {
            state.analysis_issues = Arc::new(reconciler.reconcile((*state.unreconciled_analysis_issues).clone()));
        }
    }

    /// Runs a full analysis from scratch.
    ///
    /// After this call, [`analyze_incremental()`](Self::analyze_incremental) can be used
    /// for subsequent runs.
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError`] when source scanning, codebase population, or per-file
    /// analysis fails.
    pub fn analyze(&mut self) -> Result<AnalysisResult, OrchestratorError> {
        let mut result = self.analyze_inner()?;
        result.issues = self.collect_all_issues();
        Ok(result)
    }

    /// Runs a full analysis and keeps its issues in the cache without copying them.
    ///
    /// Read the results through [`issue_collections()`](Self::issue_collections).
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`analyze()`](Self::analyze).
    pub fn analyze_without_collecting(&mut self) -> Result<(), OrchestratorError> {
        self.analyze_inner().map(drop)
    }

    fn analyze_inner(&mut self) -> Result<AnalysisResult, OrchestratorError> {
        self.reset_analysis();
        let result = self.run_full_analysis();
        if result.is_err() {
            self.reset_analysis();
        }

        result
    }

    fn reset_analysis(&mut self) {
        self.initialized = false;
        self.needs_full_rebuild = true;
        self.codebase = CodebaseMetadata::new();
        self.symbol_references = None;
        self.native_symbol_references = SymbolReferences::new();
        self.external_symbol_references = SymbolReferences::new();
        self.late_symbol_references = SymbolReferences::new();
        self.file_states = HashMap::default();
        self.codebase_issues = Arc::default();
        self.lifecycle_issues = Arc::default();
        self.project_hooks_pending = false;
        self.project_hook_issues = IssueCollection::new();
        self.analysis_snapshots = HashMap::default();
        self.editor_files = HashMap::default();
        self.codebase_scan_plan = None;
        self.codebase_scan_files = HashMap::default();
    }

    fn run_full_analysis(&mut self) -> Result<AnalysisResult, OrchestratorError> {
        self.codebase_scan_plan = if self.scan_only {
            None
        } else {
            self.plugin_registry
                .external_codebase_scan_plan()
                .map_err(mago_analyzer::error::AnalysisError::from)?
                .map(Arc::new)
        };

        let source_files: Vec<_> = self.database.files().filter(|f| f.file_type != FileType::Builtin).collect();

        let parser_settings = self.parser_settings;
        let php_version = self.settings.version;
        let codebase_scan_plan = self.codebase_scan_plan.clone();
        let per_file_results: Vec<(FileId, u64, CodebaseMetadata, Option<CodebaseScanFile>)> = source_files
            .into_par_iter()
            .map_init(LocalArena::new, |arena, file| {
                let content_hash = xxhash_rust::xxh3::xxh3_64(file.contents.as_ref());

                let program = parse_file_with_settings(arena, &file, parser_settings);
                if program.has_errors() {
                    tracing::warn!(
                        "Encountered {} parsing error(s) in '{}'. Codebase analysis may be incomplete.",
                        program.errors.len(),
                        mago_bytes::BytesDisplay(&file.name),
                    );
                }

                let resolver = NameResolver::new(arena);
                let resolved_names = resolver.resolve(program);
                let file_signature = signature_builder::build_file_signature(&file, program, &resolved_names);
                let mut metadata = scan_program(arena, &file, program, &resolved_names, php_version);
                metadata.set_file_signature(file.id, file_signature);
                if file.file_type.is_patch() {
                    metadata.convert_partial_to_patch();
                }
                let codebase_scan = codebase_scan_plan
                    .as_deref()
                    .map(|plan| plan.capture(&file, program, &resolved_names))
                    .transpose()?
                    .flatten();

                arena.reset();

                Ok((file.id, content_hash, metadata, codebase_scan))
            })
            .collect::<Result<Vec<_>, mago_analyzer::external::ExternalAnalyzerError>>()?;

        let mut merged_codebase = (*self.base_codebase).clone();

        self.codebase_scan_files.clear();
        let mut staged: Vec<(FileId, u64, CodebaseEntrySpans)> = Vec::with_capacity(per_file_results.len());
        for (file_id, content_hash, metadata, codebase_scan) in per_file_results {
            if let Some(codebase_scan) = codebase_scan {
                self.codebase_scan_files.insert(file_id, codebase_scan);
            }

            let entry_spans = metadata.entry_spans();
            merged_codebase.extend(metadata);
            staged.push((file_id, content_hash, entry_spans));
        }

        merged_codebase.apply_patches_pass();

        let mut symbol_references = (*self.base_symbol_references).clone();
        populate_codebase(&mut merged_codebase, &mut symbol_references, WordSet::default(), HashSet::default());
        self.plugin_registry
            .run_external_codebase_scan(self.codebase_scan_files.values().cloned().collect())
            .map_err(mago_analyzer::error::AnalysisError::from)?;
        let mut file_states: HashMap<FileId, FileState> = HashMap::default();
        for (file_id, content_hash, entry_spans) in staged {
            let entry_keys = entry_spans.into_owned_keys(&merged_codebase);
            file_states.insert(
                file_id,
                FileState {
                    content_hash,
                    entry_keys,
                    unreconciled_analysis_issues: Arc::default(),
                    analysis_issues: Arc::default(),
                    codebase_issues: Arc::default(),
                    deferred_pragmas: None,
                    late_symbol_references: SymbolReferences::new(),
                },
            );
        }

        let SelectiveAnalysisOutput {
            result: mut analysis_result,
            native_symbol_references,
            external_symbol_references,
            late_symbol_references,
            late_symbol_references_by_file,
            per_file_issues,
            per_file_pragmas,
            snapshots,
            editor_files,
            codebase_issues: all_codebase_issues,
            project_hook_issues,
        } =
            self.run_analyzer_selective(&mut merged_codebase, symbol_references, &self.settings, &HashSet::default())?;
        self.project_hook_issues = project_hook_issues.unwrap_or_default();
        self.external_symbol_references = external_symbol_references;
        self.late_symbol_references = late_symbol_references;
        self.replace_references(&mut analysis_result, native_symbol_references);
        self.lifecycle_issues = Arc::new(std::mem::take(&mut analysis_result.issues));
        self.analysis_snapshots = snapshots.into_iter().map(|snapshot| (snapshot.file_id(), snapshot)).collect();
        self.editor_files = editor_files;

        // Distribute codebase issues to per-file caches.
        self.file_states = file_states;
        self.codebase_issues = Arc::default();
        self.distribute_codebase_issues(all_codebase_issues);

        for (file_id, issues) in per_file_issues {
            if let Some(state) = self.file_states.get_mut(&file_id) {
                state.unreconciled_analysis_issues = Arc::new(issues);
                state.analysis_issues = Arc::clone(&state.unreconciled_analysis_issues);
                state.deferred_pragmas = per_file_pragmas.get(&file_id).cloned();
                state.late_symbol_references =
                    late_symbol_references_by_file.get(&file_id).cloned().unwrap_or_default();
            }
        }

        self.codebase = merged_codebase;
        self.refresh_late_reference_issues();
        tracing::debug!(
            "Initial analysis: {} total issues ({} codebase-level)",
            self.issue_collections().map(IssueCollection::len).sum::<usize>(),
            self.codebase_issues.len(),
        );
        self.initialized = true;
        self.needs_full_rebuild = false;

        Ok(analysis_result)
    }

    /// Runs incremental analysis optimized for subsequent runs after file changes.
    ///
    /// # Arguments
    ///
    /// * `changed_hint` - Optional set of file IDs known to have changed (e.g. from
    ///   a file watcher). When provided, only these files are hashed to detect changes.
    ///   Files not in this set are assumed unchanged, avoiding O(all files) hashing.
    ///   Pass `None` to hash all files (correct but slower).
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError::General`] if `analyze()` has not been called yet, or when
    /// re-scanning, populator updates, or per-file analysis fails for the changed subset.
    pub fn analyze_incremental(
        &mut self,
        changed_hint: Option<&[FileId]>,
    ) -> Result<AnalysisResult, OrchestratorError> {
        let mut result = self.analyze_incremental_inner(changed_hint)?;
        result.issues = self.collect_all_issues();
        Ok(result)
    }

    /// Runs incremental analysis and keeps its issues in the cache without copying them.
    ///
    /// Read the results through [`issue_collections()`](Self::issue_collections).
    /// `changed_hint` follows [`analyze_incremental()`](Self::analyze_incremental).
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`analyze_incremental()`](Self::analyze_incremental).
    pub fn analyze_incremental_without_collecting(
        &mut self,
        changed_hint: Option<&[FileId]>,
    ) -> Result<(), OrchestratorError> {
        self.analyze_incremental_inner(changed_hint).map(drop)
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn run_deferred_project_hooks(&mut self) -> Result<bool, OrchestratorError> {
        if !self.project_hooks_pending || self.needs_full_rebuild {
            return Ok(false);
        }

        let files: HashSet<FileId> = self.file_states.keys().copied().collect();
        let mut codebase = std::mem::take(&mut self.codebase);
        let symbol_references = std::mem::take(&mut self.native_symbol_references);
        let codebase_issues = Arc::clone(&self.codebase_issues);
        let defer = std::mem::replace(&mut self.defer_project_hooks, false);
        let output = self.run_analyzer_selective(&mut codebase, symbol_references, &self.settings, &files);
        self.defer_project_hooks = defer;
        match output {
            Ok(output) => {
                let hashes = HashMap::default();
                self.finish_selective_analysis(output, codebase, Vec::new(), &hashes, &files, &files, &files, false);
                self.codebase_issues = codebase_issues;
                Ok(true)
            }
            Err(error) => {
                self.reset_analysis();
                Err(error)
            }
        }
    }

    fn analyze_incremental_inner(
        &mut self,
        changed_hint: Option<&[FileId]>,
    ) -> Result<AnalysisResult, OrchestratorError> {
        if self.needs_full_rebuild {
            return self.analyze_inner();
        }

        if !self.initialized {
            return Err(OrchestratorError::General(
                "analyze() must be called before analyze_incremental()".to_string(),
            ));
        }

        match self.try_analyze_incremental(changed_hint) {
            Ok(Some(result)) => {
                self.codebase.safe_symbols = WordSet::default();
                self.codebase.safe_symbol_members = HashSet::default();
                Ok(result)
            }
            Ok(None) => self.analyze_inner(),
            Err(error) => {
                self.reset_analysis();
                Err(error)
            }
        }
    }

    fn try_analyze_incremental(
        &mut self,
        changed_hint: Option<&[FileId]>,
    ) -> Result<Option<AnalysisResult>, OrchestratorError> {
        let source_files: Vec<_> = self.database.files().filter(|f| f.file_type != FileType::Builtin).collect();

        let mut changed_files = Vec::new();
        let mut unchanged_file_ids = Vec::with_capacity(source_files.len());
        let mut file_hashes: HashMap<FileId, u64> = HashMap::default();

        // Detect deleted files (present in cache but no longer in database)
        let current_file_ids: HashSet<FileId> = source_files.iter().map(|f| f.id).collect();
        let current_editor_files: HashSet<FileId> = if self.editor_artifacts {
            source_files.iter().filter(|file| file.file_type == FileType::Host).map(|file| file.id).collect()
        } else {
            HashSet::default()
        };
        let deleted_count = self.file_states.keys().filter(|id| !current_file_ids.contains(id)).count();
        if deleted_count > 0 {
            tracing::debug!("{} file(s) deleted since last run", deleted_count);

            // A deleted patch leaves its refinements already folded into the vendor / built-in
            // baseline with nothing left to undo them: the apply pass only runs for patches present
            // in the new scans, and the vendor file it targeted is untouched. Fall back to a full
            // reanalyze so the affected baselines are rebuilt without the patch — the same policy the
            // patch-content-change path below uses.
            let patch_deleted = self
                .codebase
                .patch_class_likes
                .values()
                .map(|meta| meta.span.file_id)
                .chain(self.codebase.patch_function_likes.values().map(|meta| meta.span.file_id))
                .chain(self.codebase.patch_constants.values().map(|meta| meta.span.file_id))
                .any(|file_id| !current_file_ids.contains(&file_id));
            if patch_deleted {
                return Ok(None);
            }
        }

        if let Some(hint) = changed_hint {
            let hint_set: HashSet<FileId> = hint.iter().copied().collect();

            for file in &source_files {
                if hint_set.contains(&file.id) || !self.file_states.contains_key(&file.id) {
                    let hash = xxhash_rust::xxh3::xxh3_64(file.contents.as_ref());
                    file_hashes.insert(file.id, hash);

                    if let Some(prev_state) = self.file_states.get(&file.id) {
                        if prev_state.content_hash == hash {
                            unchanged_file_ids.push(file.id);
                            tracing::trace!(
                                "File unchanged (hash match despite watcher hint): {}",
                                mago_bytes::BytesDisplay(&file.name)
                            );
                        } else {
                            changed_files.push(file);
                            tracing::debug!("File changed: {}", mago_bytes::BytesDisplay(&file.name));
                        }
                    } else {
                        changed_files.push(file);
                        tracing::debug!("New file: {}", mago_bytes::BytesDisplay(&file.name));
                    }
                } else {
                    if let Some(prev_state) = self.file_states.get(&file.id) {
                        file_hashes.insert(file.id, prev_state.content_hash);
                    }

                    unchanged_file_ids.push(file.id);
                }
            }
        } else {
            let all_hashes: HashMap<FileId, u64> = source_files
                .par_iter()
                .map(|file| {
                    let hash = xxhash_rust::xxh3::xxh3_64(file.contents.as_ref());
                    (file.id, hash)
                })
                .collect();

            for file in &source_files {
                let current_hash = all_hashes[&file.id];
                file_hashes.insert(file.id, current_hash);

                if let Some(prev_state) = self.file_states.get(&file.id) {
                    if prev_state.content_hash == current_hash {
                        unchanged_file_ids.push(file.id);
                        tracing::trace!("File unchanged (cached): {}", mago_bytes::BytesDisplay(&file.name));
                    } else {
                        changed_files.push(file);
                        tracing::debug!("File changed (hash mismatch): {}", mago_bytes::BytesDisplay(&file.name));
                    }
                } else {
                    changed_files.push(file);
                    tracing::debug!("New file (not in cache): {}", mago_bytes::BytesDisplay(&file.name));
                }
            }
        }

        if changed_files.is_empty() && deleted_count == 0 {
            tracing::debug!("No files changed, keeping cached issues");
            return Ok(Some(AnalysisResult::new(SymbolReferences::new())));
        }

        // When a vendor file changes, patch files that were unchanged by content must still be
        // re-scanned so `apply_patches_pass` runs against the updated vendor state. This
        // handles both class-method and free-function cases: a method (or function) removed from
        // the vendor makes the corresponding patch entry an orphan, which `apply_patches_pass`
        // already detects and reports.
        let any_vendor_changed = changed_files.iter().any(|f| f.file_type == FileType::Vendored);
        if any_vendor_changed {
            let source_files_by_id: HashMap<FileId, &_> = source_files.iter().map(|f| (f.id, f)).collect();
            let mut i = 0;
            while i < unchanged_file_ids.len() {
                if self.database.get(&unchanged_file_ids[i]).is_ok_and(|f| f.file_type.is_patch()) {
                    let fid = unchanged_file_ids.swap_remove(i);
                    if let Some(&file) = source_files_by_id.get(&fid) {
                        changed_files.push(file);
                    }
                } else {
                    i += 1;
                }
            }
        }

        let parser_settings = self.parser_settings;
        let php_version = self.settings.version;
        let codebase_scan_plan = self.codebase_scan_plan.clone();
        let scan_files = |files: Vec<&Arc<File>>| {
            files
                .into_par_iter()
                .map_init(LocalArena::new, |arena, file| {
                    let program = parse_file_with_settings(arena, file, parser_settings);
                    if program.has_errors() {
                        tracing::warn!(
                            "Encountered {} parsing error(s) in '{}'. Codebase analysis may be incomplete.",
                            program.errors.len(),
                            mago_bytes::BytesDisplay(&file.name),
                        );
                    }

                    let resolver = NameResolver::new(arena);
                    let resolved_names = resolver.resolve(program);
                    let mut metadata = scan_program(arena, file, program, &resolved_names, php_version);
                    metadata.set_file_signature(
                        file.id,
                        signature_builder::build_file_signature(file, program, &resolved_names),
                    );
                    if file.file_type.is_patch() {
                        metadata.convert_partial_to_patch();
                    }
                    let codebase_scan = codebase_scan_plan
                        .as_deref()
                        .map(|plan| plan.capture(file, program, &resolved_names))
                        .transpose()?
                        .flatten();

                    arena.reset();

                    Ok((file.id, metadata, codebase_scan))
                })
                .collect::<Result<Vec<_>, mago_analyzer::external::ExternalAnalyzerError>>()
                .map_err(mago_analyzer::error::AnalysisError::from)
        };

        let mut scanned_files: Vec<(FileId, CodebaseMetadata, Option<CodebaseScanFile>)> = scan_files(changed_files)?;

        // Metadata keeps the links and the inherited types it was populated with, and only a new scan clears them.
        let stale_files = self.files_with_stale_metadata(&source_files, &current_file_ids, &scanned_files);
        if !stale_files.is_empty() {
            if stale_files.iter().any(|file| file.file_type == FileType::Vendored)
                && source_files.iter().any(|file| file.file_type.is_patch())
            {
                return Ok(None);
            }

            let stale_ids: HashSet<FileId> = stale_files.iter().map(|file| file.id).collect();
            unchanged_file_ids.retain(|id| !stale_ids.contains(id));
            scanned_files.extend(scan_files(stale_files)?);
        }

        // A patch whose content actually changed requires rebuilding the merged codebase from
        // scratch. Patches that were force-rescanned due to a vendor change (same hash) go
        // through the normal incremental path: `apply_patches_pass` re-applies them to the
        // freshly-updated vendor entries and generates the correct diagnostics.
        let any_patch_content_changed = scanned_files.iter().any(|(fid, _, _)| {
            self.database.get(fid).is_ok_and(|f| f.file_type.is_patch())
                && self.file_states.get(fid).is_none_or(|s| s.content_hash != file_hashes[fid])
        });
        if any_patch_content_changed {
            return Ok(None);
        }

        let scan_state_changed = self.codebase_scan_files.keys().any(|file_id| !current_file_ids.contains(file_id))
            || scanned_files
                .iter()
                .any(|(file_id, _, snapshot)| snapshot.is_some() || self.codebase_scan_files.contains_key(file_id));
        if scan_state_changed {
            self.codebase_scan_files.retain(|file_id, _| current_file_ids.contains(file_id));
        }
        let mut new_file_scans = Vec::with_capacity(scanned_files.len());
        for (file_id, metadata, snapshot) in scanned_files {
            if scan_state_changed {
                self.codebase_scan_files.remove(&file_id);
                if let Some(snapshot) = snapshot {
                    self.codebase_scan_files.insert(file_id, snapshot);
                }
            }
            new_file_scans.push((file_id, metadata));
        }
        if scan_state_changed {
            self.plugin_registry
                .run_external_codebase_scan(self.codebase_scan_files.values().cloned().collect())
                .map_err(mago_analyzer::error::AnalysisError::from)?;
        }

        let mut diff = {
            let mut diff = CodebaseDiff::new();
            let mut old_sigs = CodebaseMetadata::new();
            let mut new_sigs = CodebaseMetadata::new();

            for (file_id, metadata) in &new_file_scans {
                if self.file_has_other_reference_owner(*file_id)
                    || metadata
                        .class_likes
                        .keys()
                        .chain(metadata.constants.keys())
                        .chain(
                            metadata.function_likes.keys().filter(|(owner, _)| owner.is_empty()).map(|(_, name)| name),
                        )
                        .any(|&name| Self::reference_origin_has_other_owner(&self.codebase, name, *file_id))
                {
                    return Ok(None);
                }

                if let Some(old_sig) = self.codebase.get_file_signature(file_id) {
                    old_sigs.set_file_signature(*file_id, old_sig.clone());
                }
                if let Some(new_sig) = metadata.file_signatures.get(file_id) {
                    new_sigs.set_file_signature(*file_id, new_sig.clone());
                }
            }

            for &file_id in self.file_states.keys() {
                if !current_file_ids.contains(&file_id) {
                    if self.file_has_other_reference_owner(file_id) {
                        return Ok(None);
                    }

                    if let Some(sig) = self.codebase.get_file_signature(&file_id) {
                        old_sigs.set_file_signature(file_id, sig.clone());
                    }
                }
            }

            diff.extend(CodebaseDiff::between(&old_sigs, &new_sigs));
            diff
        };

        let aliases_changed = new_file_scans.iter().any(|(file_id, metadata)| {
            let current: HashSet<_> =
                metadata.class_like_alias_declarations().map(|(alias, target, _)| (alias, target)).collect();
            let previous: HashSet<_> = self
                .file_states
                .get(file_id)
                .map(|state| {
                    state.entry_keys.class_like_aliases.iter().map(|(alias, target, _)| (*alias, *target)).collect()
                })
                .unwrap_or_default();

            current != previous
        }) || self.file_states.iter().any(|(file_id, state)| {
            !current_file_ids.contains(file_id) && !state.entry_keys.class_like_aliases.is_empty()
        });

        if aliases_changed {
            return Ok(None);
        }

        // Which methods a class calls on `$this` decides whether a descendant's protected method is used, which
        // properties a trait accesses on `$this` decides whether a property of a class that uses it is used, and
        // neither is re-checked for an edit inside a method body.
        let decides_unused_member = new_file_scans.iter().any(|(_, metadata)| {
            metadata.class_likes.iter().any(|(name, class_like)| {
                self.codebase.class_likes.get(name).is_some_and(|previous| {
                    let methods: Vec<_> = previous
                        .methods_called_on_this
                        .symmetric_difference(&class_like.methods_called_on_this)
                        .copied()
                        .collect();
                    let properties: Vec<_> = previous
                        .properties_accessed_on_this
                        .symmetric_difference(&class_like.properties_accessed_on_this)
                        .copied()
                        .collect();

                    self.declares_inherited_member(*name, &methods, &properties)
                })
            })
        });

        if decides_unused_member {
            return Ok(None);
        }

        self.follow_moved_declarations(&new_file_scans);

        let body_only = diff.get_changed().is_empty() && deleted_count == 0;
        let mut changed_symbols = HashSet::default();
        let mut changed_class_like_names = WordSet::default();
        for (_, metadata) in &new_file_scans {
            changed_symbols.extend(metadata.function_likes.keys().copied());
            changed_symbols.extend(metadata.class_likes.keys().map(|&name| (name, mago_word::empty_word())));
            changed_symbols.extend(metadata.constants.keys().map(|&name| (name, mago_word::empty_word())));
            changed_class_like_names.extend(metadata.class_likes.keys().copied());

            if body_only && let Some(sig) = metadata.file_signatures.values().next() {
                for node in &sig.ast_nodes {
                    changed_symbols.extend(node.children.iter().map(|child| (node.name, child.name)));
                }
            }
        }

        if !body_only {
            for &file_id in &unchanged_file_ids {
                let Some(sig) = self.codebase.get_file_signature(&file_id) else {
                    continue;
                };

                for node in &sig.ast_nodes {
                    diff.add_keep_entry((node.name, mago_word::empty_word()));

                    for child in &node.children {
                        diff.add_keep_entry((node.name, child.name));
                    }
                }
            }
        }

        if body_only {
            let mut merged_codebase = std::mem::take(&mut self.codebase);
            // Two-pass update: remove all old entries first, then add all new entries.
            for (file_id, _new_metadata) in &new_file_scans {
                if let Some(prev_state) = self.file_states.get(file_id) {
                    merged_codebase.remove_entries_by_keys(&prev_state.entry_keys);
                }
            }
            let scanned_entries = self.apply_scan_results(&mut merged_codebase, new_file_scans);

            let files_to_skip: HashSet<FileId> = unchanged_file_ids.iter().copied().collect();
            let mut symbol_references = std::mem::take(&mut self.native_symbol_references);

            let mut changed_file_names: Vec<mago_word::Word> = Vec::new();
            for (file_id, _) in &scanned_entries {
                // Collect file names for file-level reference cleanup
                if let Ok(file) = self.database.get(file_id) {
                    changed_file_names.push(mago_word::word(&file.name));
                }
            }

            let reference_symbols = changed_symbols
                .iter()
                .map(|&key| if key.0.is_empty() { (key.1, mago_word::empty_word()) } else { key })
                .collect();

            symbol_references.remove_body_references_for_symbols(&reference_symbols, &changed_file_names);

            // Changed classes had their old metadata removed and fresh (unpopulated) metadata added,
            // so the populator must repopulate them to rebuild parent resolution, overridden_method_ids, etc.
            let safe_symbols: WordSet = merged_codebase
                .class_likes
                .keys()
                .copied()
                .filter(|name| !changed_class_like_names.contains(name))
                .collect();
            populate_codebase_after_body_edit(
                &mut merged_codebase,
                &mut symbol_references,
                safe_symbols,
                changed_symbols,
            );
            let output =
                self.run_analyzer_selective(&mut merged_codebase, symbol_references, &self.settings, &files_to_skip)?;

            return Ok(Some(self.finish_selective_analysis(
                output,
                merged_codebase,
                scanned_entries,
                &file_hashes,
                &files_to_skip,
                &current_editor_files,
                &current_file_ids,
                false,
            )));
        }

        let mut merged_codebase = std::mem::take(&mut self.codebase);

        for (file_id, prev_state) in &self.file_states {
            if !current_file_ids.contains(file_id) {
                merged_codebase.remove_entries_by_keys(&prev_state.entry_keys);
            }
        }

        // Two-pass update: remove all old entries first, then add all new entries.
        // This prevents ordering issues where adding a class from a new file and then
        // removing old entries from a different file could accidentally remove the
        // newly-added class (when a class moves between files).
        for (file_id, _new_metadata) in &new_file_scans {
            if let Some(prev_state) = self.file_states.get(file_id) {
                merged_codebase.remove_entries_by_keys(&prev_state.entry_keys);
            }
        }
        let scanned_entries = self.apply_scan_results(&mut merged_codebase, new_file_scans);

        if merged_codebase.populate_class_like_aliases() {
            return Ok(None);
        }

        merged_codebase.safe_symbols.clear();
        merged_codebase.safe_symbol_members.clear();

        let Some(invalid_files) = merged_codebase.mark_safe_symbols(&diff, &self.native_symbol_references) else {
            tracing::warn!("Invalidation cascade too expensive (>5000 steps), falling back to full analysis");

            return Ok(None);
        };

        // A scanned class has lost what it inherited, even when its own signature is unchanged.
        merged_codebase.safe_symbols.retain(|name| !changed_class_like_names.contains(name));

        // Ensure classes that depend on changed class_likes are not marked safe.
        // This handles cases where reference graph edges were lost (e.g., a parent
        // class was deleted and later re-added — the child→parent reference edge
        // was removed when the parent was deleted, so the cascade can't reach the child).
        {
            let changed_class_like_names: WordSet = diff
                .get_changed()
                .iter()
                .filter(|key| key.1.is_empty() && merged_codebase.class_likes.contains_key(&key.0))
                .map(|key| key.0)
                .collect();

            if !changed_class_like_names.is_empty() {
                let to_unsafify: Vec<mago_word::Word> = merged_codebase
                    .class_likes
                    .iter()
                    .filter(|(name, _)| merged_codebase.safe_symbols.contains(name))
                    .filter(|(_, metadata)| {
                        metadata.direct_parent_class.is_some_and(|p| changed_class_like_names.contains(&p))
                            || metadata.direct_parent_interfaces.iter().any(|i| changed_class_like_names.contains(i))
                            || metadata.used_traits.iter().any(|t| changed_class_like_names.contains(t))
                    })
                    .map(|(name, _)| *name)
                    .collect();

                for name in to_unsafify {
                    merged_codebase.safe_symbols.remove(&name);
                }
            }
        }

        let mut dirty_symbols = changed_symbols;
        dirty_symbols.extend(diff.get_changed().iter().copied());

        let mut symbol_references = std::mem::take(&mut self.native_symbol_references);
        if deleted_count > 0 {
            let current_file_names = source_files.iter().map(|file| mago_word::word(file.name.as_ref())).collect();
            symbol_references.retain_references_from_files(&current_file_names);
        }

        symbol_references.remove_dirty_symbol_references(&dirty_symbols);
        if !self.clear_invalidated_host_bodies(
            &mut merged_codebase,
            &mut symbol_references,
            &unchanged_file_ids,
            &invalid_files,
        ) {
            return Ok(None);
        }

        let safe_symbols = std::mem::take(&mut merged_codebase.safe_symbols);
        let safe_symbol_members = std::mem::take(&mut merged_codebase.safe_symbol_members);

        populate_codebase_targeted(
            &mut merged_codebase,
            &mut symbol_references,
            safe_symbols,
            safe_symbol_members,
            dirty_symbols,
        );
        let mut files_to_skip: HashSet<FileId> = HashSet::default();
        for &file_id in &unchanged_file_ids {
            if self.can_skip_file(&merged_codebase, file_id, &invalid_files) {
                files_to_skip.insert(file_id);
            }
        }

        let reanalyzed_file_names: WordSet = scanned_entries
            .iter()
            .map(|(file_id, _)| *file_id)
            .chain(unchanged_file_ids.iter().copied().filter(|file_id| !files_to_skip.contains(file_id)))
            .filter_map(|file_id| self.database.get(&file_id).ok())
            .map(|file| mago_word::word(file.name.as_ref()))
            .collect();
        symbol_references.remove_references_from_files(&reanalyzed_file_names);

        // For files that will be re-analyzed (not skipped), remove their symbols from
        // safe_symbols/safe_symbol_members. When diff=true, the analyzer skips safe classes,
        // but since we replace per-file issues wholesale, skipped classes would lose their issues.
        // Only files in files_to_skip keep their cached issues; all others are fully re-analyzed.
        {
            let mut symbols_to_unsafify = Vec::new();
            let mut members_to_unsafify = Vec::new();

            for &file_id in &unchanged_file_ids {
                if !files_to_skip.contains(&file_id)
                    && let Some(sig) = merged_codebase.get_file_signature(&file_id)
                {
                    for node in &sig.ast_nodes {
                        symbols_to_unsafify.push(node.name);
                        for child in &node.children {
                            members_to_unsafify.push((node.name, child.name));
                        }
                    }
                }
            }

            // Also clear for changed files (they are always re-analyzed).
            symbols_to_unsafify.extend(changed_class_like_names);
            for (file_id, _) in &scanned_entries {
                // Use file signature nodes (not metadata keys) for consistency with
                // how unchanged files are unsafified. File signature nodes use
                // (name, empty) for top-level symbols, matching safe_symbols format.
                // This differs from function_likes keys which use (empty, name) for
                // standalone functions.
                if let Some(sig) = merged_codebase.get_file_signature(file_id) {
                    for node in &sig.ast_nodes {
                        symbols_to_unsafify.push(node.name);
                        for child in &node.children {
                            members_to_unsafify.push((node.name, child.name));
                        }
                    }
                }
            }

            for name in symbols_to_unsafify {
                merged_codebase.safe_symbols.remove(&name);
            }
            for key in members_to_unsafify {
                merged_codebase.safe_symbol_members.remove(&key);
            }
        }

        let output =
            self.run_analyzer_selective(&mut merged_codebase, symbol_references, &self.settings, &files_to_skip)?;

        Ok(Some(self.finish_selective_analysis(
            output,
            merged_codebase,
            scanned_entries,
            &file_hashes,
            &files_to_skip,
            &current_editor_files,
            &current_file_ids,
            true,
        )))
    }

    /// Moves what other files know about the place of a declaration along with it: their editor data, the
    /// notes of their issues, and the constants that classes inherit. An edit that only moves a declaration
    /// changes no signature, so nothing else updates them.
    fn follow_moved_declarations(&mut self, new_file_scans: &[(FileId, CodebaseMetadata)]) {
        // Where each declaration started before the edit and where it starts now.
        let mut starts: HashMap<FileId, Vec<(u32, u32)>> = HashMap::default();
        let mut follow = |old: Option<Span>, new: Option<Span>| {
            if let (Some(old), Some(new)) = (old, new)
                && old.file_id == new.file_id
            {
                starts.entry(old.file_id).or_default().push((old.start.offset, new.start.offset));
            }
        };
        for (_, metadata) in new_file_scans {
            for (id, function) in &metadata.function_likes {
                let Some(old) = self.codebase.function_likes.get(id) else { continue };
                follow(Some(old.span), Some(function.span));
                follow(old.name_span, function.name_span);
                for (old, parameter) in old.parameters.iter().zip(&function.parameters) {
                    follow(Some(old.span), Some(parameter.span));
                    follow(Some(old.name_span), Some(parameter.name_span));
                }
            }
            for (name, constant) in &metadata.constants {
                follow(self.codebase.constants.get(name).map(|old| old.span), Some(constant.span));
            }
            for (name, class) in &metadata.class_likes {
                let Some(old) = self.codebase.class_likes.get(name) else { continue };
                follow(Some(old.span), Some(class.span));
                follow(old.name_span, class.name_span);
                for (properties, old) in
                    [(&class.properties, &old.properties), (&class.magic_properties, &old.magic_properties)]
                {
                    for (name, property) in properties {
                        let Some(old) = old.get(name) else { continue };
                        follow(old.span, property.span);
                        follow(old.name_span, property.name_span);
                    }
                }
                for (name, case) in &class.enum_cases {
                    follow(old.enum_cases.get(name).map(|old| old.name_span), Some(case.name_span));
                }
                for (name, constant) in &class.constants {
                    let declared = old.constants.get(name).filter(|constant| old.span.contains(&constant.span));
                    follow(declared.map(|old| old.span), Some(constant.span));
                }
            }
        }
        starts.retain(|_, starts| starts.iter().any(|(old, new)| old != new));
        if starts.is_empty() {
            return;
        }

        for starts in starts.values_mut() {
            starts.sort_unstable();
        }
        let is_stale = |span: &Span| starts.contains_key(&span.file_id);
        let follow = |span: &mut Span| {
            let Some(starts) = starts.get(&span.file_id) else { return };
            let next = starts.partition_point(|(old, _)| *old <= span.start.offset);
            if let Some((old, new)) = next.checked_sub(1).map(|index| starts[index]) {
                span.start.offset = span.start.offset - old + new;
                span.end.offset = span.end.offset - old + new;
            }
        };

        let mut inherited = HashSet::default();
        for class in new_file_scans.iter().flat_map(|(_, metadata)| metadata.class_likes.values()) {
            let heirs = self.codebase.all_class_like_descendants.get(&class.name).into_iter().flatten();
            inherited.extend(heirs.flat_map(|heir| class.constants.keys().map(|name| (*heir, *name))));
        }
        for (heir, name) in inherited {
            let heir = self.codebase.class_likes.get_mut(&heir);
            if let Some(constant) = heir.and_then(|heir| heir.constants.get_mut(&name)) {
                follow(&mut constant.span);
            }
        }
        self.editor_files.par_iter_mut().filter(|(file_id, _)| !starts.contains_key(file_id)).for_each(|(_, data)| {
            let methods = data.methods.iter().filter_map(|row| row.declaration.as_ref());
            if !methods.chain(data.members.iter().filter_map(|row| row.declaration.as_ref())).any(is_stale) {
                return;
            }
            let data = Arc::make_mut(data);
            data.methods.iter_mut().filter_map(|row| row.declaration.as_mut()).for_each(follow);
            data.members.iter_mut().filter_map(|row| row.declaration.as_mut()).for_each(follow);
        });
        self.file_states.par_iter_mut().filter(|(file_id, _)| !starts.contains_key(file_id)).for_each(|(_, state)| {
            for issues in [&mut state.unreconciled_analysis_issues, &mut state.codebase_issues] {
                if issues.iter().flat_map(|issue| &issue.annotations).any(|note| is_stale(&note.span)) {
                    let issues = Arc::make_mut(issues).iter_mut();
                    issues.flat_map(|issue| &mut issue.annotations).for_each(|note| follow(&mut note.span));
                }
            }
        });
    }

    /// Applies the output of a selective analysis to the cached per-file state.
    #[allow(clippy::too_many_arguments)]
    fn finish_selective_analysis(
        &mut self,
        output: SelectiveAnalysisOutput,
        merged_codebase: CodebaseMetadata,
        scanned_entries: Vec<(FileId, CodebaseEntrySpans)>,
        file_hashes: &HashMap<FileId, u64>,
        files_to_skip: &HashSet<FileId>,
        current_editor_files: &HashSet<FileId>,
        current_file_ids: &HashSet<FileId>,
        prune_file_states: bool,
    ) -> AnalysisResult {
        let SelectiveAnalysisOutput {
            result: mut analysis_result,
            native_symbol_references,
            external_symbol_references,
            late_symbol_references,
            mut late_symbol_references_by_file,
            mut per_file_issues,
            per_file_pragmas,
            snapshots,
            editor_files,
            codebase_issues: new_codebase_issues,
            project_hook_issues,
        } = output;
        self.project_hooks_pending = project_hook_issues.is_none();
        if let Some(issues) = project_hook_issues {
            self.project_hook_issues = issues;
        }
        self.external_symbol_references = external_symbol_references;
        self.late_symbol_references = late_symbol_references;
        self.replace_references(&mut analysis_result, native_symbol_references);
        self.lifecycle_issues = Arc::new(std::mem::take(&mut analysis_result.issues));
        self.editor_files.retain(|file_id, _| current_editor_files.contains(file_id));
        for (file_id, editor_data) in editor_files {
            self.editor_files.entry(file_id).insert_entry(editor_data);
        }
        self.analysis_snapshots.retain(|file_id, _| current_file_ids.contains(file_id));
        for snapshot in snapshots {
            self.analysis_snapshots.insert(snapshot.file_id(), snapshot);
        }

        if prune_file_states {
            self.file_states.retain(|id, _| current_file_ids.contains(id));
        }

        let changed_file_ids: HashSet<FileId> = scanned_entries.iter().map(|(fid, _)| *fid).collect();
        let re_analyzed_unchanged: Vec<FileId> = per_file_issues
            .keys()
            .filter(|fid| self.file_states.contains_key(fid) && !changed_file_ids.contains(fid))
            .copied()
            .collect();

        // Clear codebase issues for files that were NOT skipped (their symbols were re-populated).
        // Files in files_to_skip keep their old codebase_issues intact.
        for (file_id, state) in self.file_states.iter_mut() {
            if !files_to_skip.contains(file_id) {
                state.codebase_issues = Arc::default();
            }
        }

        // Distribute new codebase issues (from re-populated symbols) to per-file caches.
        self.codebase_issues = Arc::default();
        self.distribute_codebase_issues(new_codebase_issues);

        for file_id in re_analyzed_unchanged {
            if let Some(issues) = per_file_issues.remove(&file_id)
                && let Some(state) = self.file_states.get_mut(&file_id)
            {
                state.unreconciled_analysis_issues = Arc::new(issues);
                state.analysis_issues = Arc::clone(&state.unreconciled_analysis_issues);
                state.deferred_pragmas = per_file_pragmas.get(&file_id).cloned();
                state.late_symbol_references = late_symbol_references_by_file.remove(&file_id).unwrap_or_default();
            }
        }

        for (file_id, entry_spans) in scanned_entries {
            let content_hash = file_hashes[&file_id];
            let analysis_issues = Arc::new(per_file_issues.remove(&file_id).unwrap_or_default());
            // Owned keys (spans match merged) so a future touch of this file does
            // not clobber a rival file that won the tiebreak over this one.
            let entry_keys = entry_spans.into_owned_keys(&merged_codebase);
            let codebase_issues =
                self.file_states.get(&file_id).map(|s| Arc::clone(&s.codebase_issues)).unwrap_or_default();
            let deferred_pragmas = per_file_pragmas.get(&file_id).cloned();
            let late_symbol_references = late_symbol_references_by_file.remove(&file_id).unwrap_or_default();
            self.file_states.insert(
                file_id,
                FileState {
                    content_hash,
                    entry_keys,
                    unreconciled_analysis_issues: Arc::clone(&analysis_issues),
                    analysis_issues,
                    codebase_issues,
                    deferred_pragmas,
                    late_symbol_references,
                },
            );
        }

        self.codebase = merged_codebase;
        self.refresh_late_reference_issues();

        analysis_result
    }

    fn can_skip_file(&self, codebase: &CodebaseMetadata, file_id: FileId, invalid_files: &WordSet) -> bool {
        if self.database.get(&file_id).is_ok_and(|file| invalid_files.contains(&mago_word::word(file.name.as_ref()))) {
            return false;
        }

        codebase.get_file_signature(&file_id).is_some_and(|signature| {
            signature.ast_nodes.iter().all(|node| {
                (node.name.is_empty() || codebase.safe_symbols.contains(&node.name))
                    && node.children.iter().all(|child| {
                        child.name.is_empty() || codebase.safe_symbol_members.contains(&(node.name, child.name))
                    })
            })
        })
    }

    fn files_of_descendants(&self, name: Word) -> impl Iterator<Item = FileId> + '_ {
        self.codebase
            .all_class_like_descendants
            .get(&name)
            .into_iter()
            .flatten()
            .filter_map(|descendant| Some(self.codebase.class_likes.get(descendant)?.span.file_id))
    }

    /// The unchanged files whose metadata may be out of date after the scanned files changed: they declare a class
    /// that inherits from a changed one, or name a symbol that no scanned file declares anymore, as a file does that
    /// declares the same symbol and that the removed declaration hid.
    fn files_with_stale_metadata<'files>(
        &self,
        source_files: &'files [Arc<File>],
        current_file_ids: &HashSet<FileId>,
        scanned_files: &[(FileId, CodebaseMetadata, Option<CodebaseScanFile>)],
    ) -> Vec<&'files Arc<File>> {
        let scanned: HashSet<FileId> = scanned_files.iter().map(|(id, ..)| *id).collect();
        let mut classes = WordSet::default();
        let mut functions = WordSet::default();
        let mut constants = WordSet::default();
        let is_replaced = |id: &FileId| scanned.contains(id) || !current_file_ids.contains(id);
        for (_, state) in self.file_states.iter().filter(|(id, _)| is_replaced(id)) {
            let keys = &state.entry_keys;
            classes.extend(&keys.class_like_names);
            functions
                .extend(keys.function_like_keys.iter().filter(|(owner, _)| owner.is_empty()).map(|(_, name)| name));
            constants.extend(&keys.constant_names);
        }

        // An anonymous class or a closure is named by its position, and no other file can name it.
        let is_named = |name: &Word| !name.as_bytes().iter().any(|byte| matches!(byte, b':' | b'@' | b'{'));
        for (_, metadata, _) in scanned_files {
            classes.retain(|name| !metadata.class_likes.contains_key(name));
            functions.retain(|name| !metadata.function_likes.contains_key(&(mago_word::empty_word(), *name)));
            constants.retain(|name| !metadata.constants.contains_key(name));
        }
        classes.retain(is_named);
        functions.retain(is_named);

        let mut descendants: HashSet<FileId> = HashSet::default();
        for (id, metadata, _) in scanned_files {
            let new_signature = metadata.file_signatures.get(id);
            let diff = compute_file_diff(*id, self.codebase.get_file_signature(id), new_signature);
            descendants.extend(
                diff.get_changed()
                    .iter()
                    .filter(|key| key.1.is_empty())
                    .flat_map(|key| self.files_of_descendants(key.0)),
            );
        }
        descendants.extend(classes.iter().flat_map(|name| self.files_of_descendants(*name)));
        if descendants.is_empty() && classes.is_empty() && functions.is_empty() && constants.is_empty() {
            return Vec::new();
        }

        let original_class_name = |name: &Word| self.codebase.class_likes.get(name).map(|class| class.original_name);
        let original_function_name = |name: &Word| {
            let key = (mago_word::empty_word(), *name);
            self.codebase.function_likes.get(&key).map(|function| function.original_name)
        };
        let finders: Vec<_> = classes
            .iter()
            .map(|name| original_class_name(name).unwrap_or(*name))
            .chain(functions.iter().map(|name| original_function_name(name).unwrap_or(*name)))
            .chain(constants.iter().copied())
            .map(|name| {
                let short = name.as_bytes().rsplit(|byte| *byte == b'\\').next().unwrap_or_default();
                memchr::memmem::Finder::new(short).into_owned()
            })
            .collect();

        source_files
            .par_iter()
            .filter(|file| !scanned.contains(&file.id))
            .filter(|file| {
                descendants.contains(&file.id) || finders.iter().any(|finder| finder.find(&file.contents).is_some())
            })
            .collect()
    }

    /// Whether a class that extends or uses `ancestor` declares one of `methods` or `properties`.
    fn declares_inherited_member(&self, ancestor: Word, methods: &[Word], properties: &[Word]) -> bool {
        if methods.is_empty() && properties.is_empty() {
            return false;
        }

        self.codebase.class_likes.values().any(|class_like| {
            (methods.iter().any(|name| class_like.methods.contains(name))
                || properties.iter().any(|name| class_like.properties.contains_key(name)))
                && (class_like.all_parent_classes.contains(&ancestor)
                    || class_like.used_traits.contains(&ancestor)
                    || class_like.all_parent_classes.iter().any(|parent| {
                        self.codebase
                            .class_likes
                            .get(parent)
                            .is_some_and(|parent| parent.used_traits.contains(&ancestor))
                    }))
        })
    }

    fn file_has_other_reference_owner(&self, file_id: FileId) -> bool {
        self.codebase.get_file_signature(&file_id).is_some_and(|signature| {
            signature
                .ast_nodes
                .iter()
                .any(|node| Self::reference_origin_has_other_owner(&self.codebase, node.name, file_id))
        })
    }

    fn reference_origin_has_other_owner(codebase: &CodebaseMetadata, name: mago_word::Word, file_id: FileId) -> bool {
        codebase.class_likes.get(&name).is_some_and(|metadata| metadata.span.file_id != file_id)
            || codebase
                .function_likes
                .get(&(mago_word::empty_word(), name))
                .is_some_and(|metadata| metadata.span.file_id != file_id)
            || codebase.constants.get(&name).is_some_and(|metadata| metadata.span.file_id != file_id)
    }

    fn clear_invalidated_host_bodies(
        &self,
        codebase: &mut CodebaseMetadata,
        references: &mut SymbolReferences,
        unchanged_files: &[FileId],
        invalid_files: &WordSet,
    ) -> bool {
        let mut symbols = HashSet::default();
        for &file_id in unchanged_files {
            if self.can_skip_file(codebase, file_id, invalid_files)
                || !self.database.get(&file_id).is_ok_and(|file| file.file_type == FileType::Host)
            {
                continue;
            }

            let Some(state) = self.file_states.get(&file_id) else { continue };
            for &name in &state.entry_keys.class_like_names {
                if codebase.class_likes.get(&name).is_some_and(|metadata| metadata.span.file_id == file_id) {
                    if Self::reference_origin_has_other_owner(codebase, name, file_id) {
                        return false;
                    }

                    symbols.insert((name, mago_word::empty_word()));
                }
            }

            for &key in &state.entry_keys.function_like_keys {
                if codebase.function_likes.get(&key).is_some_and(|metadata| metadata.span.file_id == file_id) {
                    if key.0.is_empty() && Self::reference_origin_has_other_owner(codebase, key.1, file_id) {
                        return false;
                    }

                    symbols.insert(if key.0.is_empty() { (key.1, mago_word::empty_word()) } else { key });
                }
            }

            for &name in &state.entry_keys.constant_names {
                if codebase.constants.get(&name).is_some_and(|metadata| metadata.span.file_id == file_id) {
                    if Self::reference_origin_has_other_owner(codebase, name, file_id) {
                        return false;
                    }

                    symbols.insert((name, mago_word::empty_word()));
                }
            }
        }

        if symbols.is_empty() {
            return true;
        }

        references.remove_body_references_for_symbols(&symbols, &[]);
        for (name, member) in symbols {
            if member.is_empty() {
                codebase.safe_symbols.remove(&name);
            } else {
                codebase.safe_symbol_members.remove(&(name, member));
            }
        }

        true
    }

    /// Analyzes a single file and returns both its issues and the
    /// [`AnalysisArtifacts`] (per-expression types, assertions, inferred
    /// returns, etc.) produced during analysis.
    ///
    /// Used by editor integrations that need precise type information at
    /// arbitrary cursor positions; LSP completion and hover both rely on
    /// this to answer "what's the type of `$obj` here?".
    #[must_use]
    pub fn analyze_file_with_artifacts(&self, file_id: FileId) -> Option<(IssueCollection, AnalysisArtifacts)> {
        if self.scan_only {
            return None;
        }

        let external_session = self.plugin_registry.create_external_analysis_session(self.database.files());
        let file = self.database.get(&file_id).ok()?;

        let arena = LocalArena::new();
        let program = parse_file_with_settings(&arena, &file, self.parser_settings);
        let resolved_names = NameResolver::new(&arena).resolve(program);

        let mut issues = IssueCollection::new();
        if program.has_errors() {
            for error in program.errors.iter() {
                issues.push(Issue::from(error));
            }
        }

        let semantics_checker = SemanticsChecker::new(self.settings.version);
        issues.extend(semantics_checker.check(&file, program, &resolved_names));

        let mut analysis_result = AnalysisResult::new(SymbolReferences::new());
        let mut analyzer =
            Analyzer::new(&arena, &file, &resolved_names, &self.codebase, &self.plugin_registry, self.settings.clone());
        if let Some(session) = external_session.as_ref() {
            analyzer = analyzer.with_external_analysis_session(session);
        }
        if !self.external_symbol_references.is_empty() {
            analyzer = analyzer.with_additional_symbol_references(&self.external_symbol_references);
        }

        let artifacts = match analyzer.analyze_with_artifacts(program, &mut analysis_result) {
            Ok(artifacts) => artifacts,
            Err(err) => {
                issues.push(Issue::error(format!("Analysis error: {err}")));
                return Some((issues, AnalysisArtifacts::new()));
            }
        };

        if self.late_symbol_references.is_empty() {
            issues.extend(analysis_result.issues);
        } else {
            issues.extend(
                LateSymbolReferenceIssueReconciler::new(&self.codebase, self.symbol_references())
                    .reconcile(analysis_result.issues),
            );
        }
        Some((issues, artifacts))
    }

    /// Analyzes a single file synchronously, returning its issues.
    ///
    /// This is useful for LSP single-file analysis. It uses the current codebase
    /// state for type resolution but only reports issues for the specified file.
    pub fn analyze_file(&self, file_id: FileId) -> IssueCollection {
        if self.scan_only {
            return IssueCollection::default();
        }

        let external_session = self.plugin_registry.create_external_analysis_session(self.database.files());
        let Ok(file) = self.database.get(&file_id) else {
            tracing::error!("File with ID {:?} not found in database", file_id);
            return IssueCollection::default();
        };

        let arena = LocalArena::new();
        let program = parse_file_with_settings(&arena, &file, self.parser_settings);
        let resolved_names = NameResolver::new(&arena).resolve(program);

        let mut issues = IssueCollection::new();
        if program.has_errors() {
            for error in program.errors.iter() {
                issues.push(Issue::from(error));
            }
        }

        let semantics_checker = SemanticsChecker::new(self.settings.version);
        issues.extend(semantics_checker.check(&file, program, &resolved_names));

        let mut analysis_result = AnalysisResult::new(SymbolReferences::new());
        let mut analyzer =
            Analyzer::new(&arena, &file, &resolved_names, &self.codebase, &self.plugin_registry, self.settings.clone());
        if let Some(session) = external_session.as_ref() {
            analyzer = analyzer.with_external_analysis_session(session);
        }
        if !self.external_symbol_references.is_empty() {
            analyzer = analyzer.with_additional_symbol_references(&self.external_symbol_references);
        }

        if let Err(err) = analyzer.analyze(program, &mut analysis_result) {
            issues.push(Issue::error(format!("Analysis error: {err}")));
        }

        if self.late_symbol_references.is_empty() {
            issues.extend(analysis_result.issues);
        } else {
            issues.extend(
                LateSymbolReferenceIssueReconciler::new(&self.codebase, self.symbol_references())
                    .reconcile(analysis_result.issues),
            );
        }
        issues
    }

    /// Runs the analyzer on host files.
    ///
    /// Returns `(aggregated_result, per_file_issues)` where `per_file_issues` contains
    /// only the files that were actually analyzed (not skipped).
    fn run_analyzer_selective(
        &self,
        codebase: &mut CodebaseMetadata,
        current_symbol_references: SymbolReferences,
        settings: &Settings,
        skip_files: &HashSet<FileId>,
    ) -> Result<SelectiveAnalysisOutput, OrchestratorError> {
        if self.scan_only {
            return Ok(SelectiveAnalysisOutput {
                result: AnalysisResult::new(current_symbol_references),
                native_symbol_references: None,
                external_symbol_references: SymbolReferences::new(),
                late_symbol_references: SymbolReferences::new(),
                late_symbol_references_by_file: HashMap::default(),
                per_file_issues: HashMap::default(),
                per_file_pragmas: HashMap::default(),
                snapshots: Vec::new(),
                editor_files: HashMap::default(),
                codebase_issues: codebase.take_issues(true),
                project_hook_issues: Some(IssueCollection::new()),
            });
        }

        let plugin_registry = &self.plugin_registry;
        #[cfg(not(target_arch = "wasm32"))]
        let trace_enabled = tracing::enabled!(tracing::Level::TRACE);
        #[cfg(not(target_arch = "wasm32"))]
        let snapshot_ns = AtomicU64::new(0);
        #[cfg(not(target_arch = "wasm32"))]
        let snapshot_count = AtomicU64::new(0);
        plugin_registry.prepare_external_analyzer().map_err(mago_analyzer::error::AnalysisError::from)?;
        let external_session =
            self.plugin_registry.create_external_analysis_session(self.database.files()).map(Arc::new);
        let after_file = plugin_registry
            .has_external_after_file_analysis_hooks()
            .map_err(mago_analyzer::error::AnalysisError::from)?;
        let after_analysis =
            plugin_registry.has_external_after_analysis_hooks().map_err(mago_analyzer::error::AnalysisError::from)?;
        let node_analysis_requirements =
            plugin_registry.external_node_analysis_requirements().map_err(mago_analyzer::error::AnalysisError::from)?;
        #[cfg(not(target_arch = "wasm32"))]
        let before_start = trace_enabled.then(Instant::now);
        let before = plugin_registry
            .run_external_before_analysis_hooks(
                codebase,
                external_session.as_deref(),
                self.settings.find_unused_definitions,
            )
            .map_err(mago_analyzer::error::AnalysisError::from)?;
        let references_changed = before.references != self.external_symbol_references;
        let external_symbol_references = before.references;
        let no_skip_files = HashSet::default();
        let effective_skip_files = if references_changed { &no_skip_files } else { skip_files };
        let host_files: Vec<_> = self
            .database
            .files()
            .filter(|file| file.file_type == FileType::Host && !effective_skip_files.contains(&file.id))
            .collect();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(start) = before_start {
            tracing::trace!(
                issues = before.issues.len(),
                contributed_references = external_symbol_references.count_body_references()
                    + external_symbol_references.count_signature_references(),
                references_changed,
                elapsed = ?start.elapsed(),
                "Incremental external before-analysis hooks completed."
            );
        }

        if host_files.is_empty() && effective_skip_files.is_empty() {
            tracing::warn!("No host files found for analysis.");
        }
        let settings = settings.clone();
        let parser_settings = self.parser_settings;
        #[cfg(not(target_arch = "wasm32"))]
        let analysis_duration_threshold = Duration::from_millis(u64::from(settings.slow_file_warning_threshold_ms));

        let results: Vec<_> = host_files
            .into_par_iter()
            .map_init(LocalArena::new, |arena, source_file| {
                let file_id = source_file.id;
                let mut analysis_result = AnalysisResult::new(SymbolReferences::new());

                let program = parse_file_with_settings(arena, &source_file, parser_settings);
                let resolved_names = NameResolver::new(arena).resolve(program);

                if program.has_errors() {
                    analysis_result.issues.extend(program.errors.iter().map(Issue::from));
                }

                let semantics_checker = SemanticsChecker::new(settings.version);
                let mut analyzer =
                    Analyzer::new(arena, &source_file, &resolved_names, codebase, plugin_registry, settings.clone());
                if self.editor_artifacts {
                    analyzer = analyzer.with_editor_artifacts();
                }
                if let Some(requirements) = node_analysis_requirements.as_ref() {
                    analyzer = analyzer.with_node_analysis_requirements(requirements);
                }
                if after_file || after_analysis {
                    analyzer = analyzer.with_deferred_pragmas();
                }
                if let Some(session) = external_session.as_deref() {
                    analyzer = analyzer.with_external_analysis_session(session);
                }
                if !external_symbol_references.is_empty() {
                    analyzer = analyzer.with_additional_symbol_references(&external_symbol_references);
                }

                analysis_result.issues.extend(semantics_checker.check(&source_file, program, &resolved_names));
                let artifacts = analyzer.analyze_with_artifacts(program, &mut analysis_result)?;
                let editor_data = artifacts.editor_data(&source_file.contents, codebase).map(Arc::new);
                #[cfg(not(target_arch = "wasm32"))]
                let snapshot_start = (trace_enabled && (after_file || after_analysis)).then(Instant::now);
                let snapshot = if after_file || after_analysis {
                    Some(Arc::new(
                        FileAnalysisSnapshot::new(
                            &source_file,
                            program,
                            &resolved_names,
                            &artifacts,
                            codebase,
                            node_analysis_requirements.as_ref(),
                        )
                        .map_err(|error| {
                            OrchestratorError::General(format!("Failed to retain external analysis data: {error}"))
                        })?,
                    ))
                } else {
                    None
                };
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(start) = snapshot_start {
                    snapshot_ns.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                    snapshot_count.fetch_add(1, Relaxed);
                }

                #[cfg(not(target_arch = "wasm32"))]
                if analysis_result.time_in_analysis > analysis_duration_threshold {
                    tracing::warn!(
                        "Analysis of source file '{}' took longer than {}s: {}s",
                        mago_bytes::BytesDisplay(&source_file.name),
                        analysis_duration_threshold.as_secs_f32(),
                        analysis_result.time_in_analysis.as_secs_f32()
                    );
                }

                arena.reset();

                Ok((file_id, analysis_result, snapshot, editor_data))
            })
            .collect::<Result<Vec<_>, OrchestratorError>>()?;

        #[cfg(not(target_arch = "wasm32"))]
        if trace_enabled {
            tracing::trace!(
                analyzed_files = results.len(),
                retained_snapshots = snapshot_count.load(Relaxed),
                snapshot_worker_cpu = ?Duration::from_nanos(snapshot_ns.load(Relaxed)),
                "Incremental external lifecycle parallel-phase summary."
            );
        }

        let mut aggregated_result = AnalysisResult::new(current_symbol_references);
        aggregated_result.issues = before.issues;
        let mut per_file_issues: HashMap<FileId, IssueCollection> = HashMap::default();
        let mut per_file_pragmas: HashMap<FileId, DeferredPragmas> = HashMap::default();
        let mut snapshots = Vec::new();
        let mut editor_files = HashMap::default();

        for (file_id, mut result, snapshot, editor_data) in results {
            let mut deferred_pragmas = result.take_deferred_pragmas();
            aggregated_result.symbol_references.extend(result.symbol_references);
            per_file_issues.insert(file_id, result.issues);
            if let Some(pragmas) = deferred_pragmas.pop() {
                per_file_pragmas.insert(file_id, pragmas);
            }
            debug_assert!(
                deferred_pragmas.is_empty(),
                "one file analysis must produce at most one deferred pragma state",
            );
            snapshots.extend(snapshot);
            if let Some(editor_data) = editor_data {
                editor_files.insert(file_id, editor_data);
            }
        }

        let mut late_symbol_references_by_file = HashMap::<FileId, SymbolReferences>::default();

        if after_file {
            #[cfg(not(target_arch = "wasm32"))]
            let after_file_start = trace_enabled.then(Instant::now);
            let batches = snapshots
                .par_chunks(AFTER_FILE_ANALYSIS_BATCH_SIZE)
                .map(|files| {
                    plugin_registry.run_external_after_file_analysis_batch_hooks(
                        files,
                        codebase,
                        external_session.as_deref(),
                    )
                })
                .collect::<Result<Vec<_>, _>>()
                .map_err(mago_analyzer::error::AnalysisError::from)?;
            #[cfg(not(target_arch = "wasm32"))]
            let issue_count = batches.iter().map(|batch| batch.issues.len()).sum::<usize>();
            for batch in batches {
                for issue in batch.issues {
                    let file_id = issue.annotations.first().map(|annotation| annotation.span.file_id);
                    if let Some(issues) = file_id.and_then(|file_id| per_file_issues.get_mut(&file_id)) {
                        issues.push(issue);
                    } else {
                        aggregated_result.issues.push(issue);
                    }
                }
                for (file_id, references) in batch.references_by_file {
                    late_symbol_references_by_file.entry(file_id).or_default().extend(references);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(start) = after_file_start {
                tracing::trace!(
                    files = snapshots.len(),
                    batches = snapshots.len().div_ceil(AFTER_FILE_ANALYSIS_BATCH_SIZE),
                    issues = issue_count,
                    elapsed = ?start.elapsed(),
                    "Incremental external after-file hook batches completed."
                );
            }
        }

        let mut late_symbol_references = SymbolReferences::new();
        for file_id in effective_skip_files {
            if let Some(state) = self.file_states.get(file_id) {
                late_symbol_references.extend(state.late_symbol_references.clone());
            }
        }
        for references in late_symbol_references_by_file.values() {
            late_symbol_references.extend(references.clone());
        }

        let cached_pragmas =
            effective_skip_files.iter().filter_map(|file_id| self.file_states.get(file_id)?.deferred_pragmas.clone());
        let mut pragma_reconciler = DeferredIssueReconciler::new(
            cached_pragmas.chain(per_file_pragmas.values().cloned()),
            self.database.files(),
        );
        aggregated_result.issues = pragma_reconciler.reconcile(std::mem::take(&mut aggregated_result.issues))?;
        for issues in per_file_issues.values_mut() {
            *issues = pragma_reconciler.reconcile(std::mem::take(issues))?;
        }
        for (file_id, pragmas) in &mut per_file_pragmas {
            if let Some(reconciled) = pragma_reconciler.state(*file_id) {
                *pragmas = reconciled.clone();
            }
        }

        let native_symbol_references = (!external_symbol_references.is_empty() || !late_symbol_references.is_empty())
            .then(|| aggregated_result.symbol_references.clone());
        aggregated_result.symbol_references.extend(external_symbol_references.clone());
        aggregated_result.symbol_references.extend(late_symbol_references.clone());

        let codebase_issues = codebase.take_issues(true);
        let mut project_hook_issues = None;
        if !after_analysis {
            project_hook_issues = Some(IssueCollection::new());
        } else if self.defer_project_hooks && self.initialized {
            aggregated_result.issues.extend(pragma_reconciler.reconcile(self.project_hook_issues.clone())?);
        } else {
            let analyzed = snapshots.iter().map(|snapshot| snapshot.file_id()).collect::<HashSet<_>>();
            let current = self
                .database
                .files()
                .filter(|file| file.file_type == FileType::Host)
                .map(|file| file.id)
                .collect::<HashSet<_>>();
            let mut project_files = self
                .analysis_snapshots
                .iter()
                .filter(|(file_id, _)| current.contains(file_id) && !analyzed.contains(file_id))
                .map(|(_, snapshot)| Arc::clone(snapshot))
                .collect::<Vec<_>>();
            project_files.extend(snapshots.iter().cloned());
            project_files.sort_unstable_by_key(|snapshot| snapshot.file_id());

            let mut project_result = AnalysisResult::new(aggregated_result.symbol_references.clone());
            project_result.issues.extend(aggregated_result.issues.iter().cloned());
            let late_reconciler = (!late_symbol_references.is_empty())
                .then(|| LateSymbolReferenceIssueReconciler::new(codebase, &aggregated_result.symbol_references));
            for issues in per_file_issues.values().cloned() {
                project_result.issues.extend(match late_reconciler.as_ref() {
                    Some(reconciler) => reconciler.reconcile(issues),
                    None => issues,
                });
            }
            for (file_id, state) in &self.file_states {
                if effective_skip_files.contains(file_id) {
                    let issues = (*state.unreconciled_analysis_issues).clone();
                    project_result.issues.extend(match late_reconciler.as_ref() {
                        Some(reconciler) => reconciler.reconcile(issues),
                        None => issues,
                    });
                    project_result.issues.extend(state.codebase_issues.iter().cloned());
                }
            }
            project_result.issues.extend(codebase_issues.iter().cloned());

            #[cfg(not(target_arch = "wasm32"))]
            let after_start = trace_enabled.then(Instant::now);
            let after_issues = plugin_registry
                .run_external_after_analysis_hooks(
                    &project_result,
                    &project_files,
                    codebase,
                    external_session.as_deref(),
                )
                .map_err(mago_analyzer::error::AnalysisError::from)?;
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(start) = after_start {
                tracing::trace!(
                    files = project_files.len(),
                    issues = after_issues.len(),
                    elapsed = ?start.elapsed(),
                    "Incremental external after-analysis hooks completed."
                );
            }
            project_hook_issues = Some(after_issues.clone());
            aggregated_result.issues.extend(pragma_reconciler.reconcile(after_issues)?);
        }

        aggregated_result.issues.extend(pragma_reconciler.finish()?);

        if !after_analysis {
            snapshots.clear();
        }

        Ok(SelectiveAnalysisOutput {
            result: aggregated_result,
            native_symbol_references,
            external_symbol_references,
            late_symbol_references,
            late_symbol_references_by_file,
            per_file_issues,
            per_file_pragmas,
            snapshots,
            editor_files,
            codebase_issues,
            project_hook_issues,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::similar_names)]
mod tests {
    use super::*;

    use std::borrow::Cow;
    use std::path::Path;
    use std::sync::LazyLock;

    use mago_analyzer::plugin::PluginRegistry;
    use mago_database::Database;
    use mago_database::DatabaseConfiguration;
    use mago_database::file::File;

    static PLUGIN_REGISTRY: LazyLock<Arc<PluginRegistry>> =
        LazyLock::new(|| Arc::new(PluginRegistry::with_library_providers()));

    fn make_database(files: Vec<(&str, &str)>) -> Database<'static> {
        let config = DatabaseConfiguration {
            workspace: Cow::Owned(Path::new("/test").to_path_buf()),
            paths: vec![Cow::Borrowed(b"src")],
            includes: vec![],
            patches: vec![],
            excludes: vec![],
            extensions: vec![Cow::Borrowed(b"php")],
            glob: mago_database::GlobSettings::default(),
        };

        let mut db = Database::new(config);
        for (name, contents) in files {
            db.add(File::new(
                Cow::Owned(name.as_bytes().to_vec()),
                FileType::Host,
                None,
                Cow::Owned(contents.as_bytes().to_vec()),
            ));
        }

        db
    }

    fn make_service(db: &Database<'_>) -> IncrementalAnalysisService {
        IncrementalAnalysisService::new(
            db.read_only(),
            CodebaseMetadata::new(),
            SymbolReferences::new(),
            Settings::default(),
            ParserSettings::default(),
            Arc::clone(&PLUGIN_REGISTRY),
        )
    }

    #[test]
    fn incremental_scan_merge_moves_metadata_storage() {
        let db =
            make_database(vec![("src/main.php", "<?php function value(int $argument): int { return $argument; }")]);
        let service = make_service(&db);
        let file_id = FileId::new(b"src/main.php");
        let file = service.database.get(&file_id).unwrap();
        let arena = LocalArena::new();
        let program = parse_file_with_settings(&arena, &file, service.parser_settings);
        let names = NameResolver::new(&arena).resolve(program);
        let mut scanned = scan_program(&arena, &file, program, &names, service.settings.version);
        scanned.set_file_signature(file_id, signature_builder::build_file_signature(&file, program, &names));
        let key = (mago_word::empty_word(), mago_word::word("value"));
        let function = scanned.function_likes.get_mut(&key).unwrap();
        function.parameters.reserve(8);
        let function_pointer = std::ptr::from_ref(function.as_ref());
        let parameters_pointer = function.parameters.as_ptr();
        let parameters_capacity = function.parameters.capacity();

        let mut merged = CodebaseMetadata::new();
        let mut entries = service.apply_scan_results(&mut merged, vec![(file_id, scanned)]);
        let function = &merged.function_likes[&key];
        assert_eq!(std::ptr::from_ref(function.as_ref()), function_pointer);
        assert_eq!(function.parameters.as_ptr(), parameters_pointer);
        assert_eq!(function.parameters.capacity(), parameters_capacity);
        assert_eq!(entries.len(), 1);
        let (owner, spans) = entries.pop().unwrap();
        assert_eq!(owner, file_id);
        assert_eq!(spans.into_owned_keys(&merged).function_like_keys, vec![key]);
    }

    #[test]
    fn replacing_editor_files_keeps_map_capacity() {
        let names = ["a", "b", "c"];
        let paths = names.map(|name| format!("src/{name}.php"));
        let sources = names.map(|name| format!("<?php function {name}(): int {{ return 1; }}"));
        let mut db =
            make_database(paths.iter().zip(&sources).map(|(path, source)| (path.as_str(), source.as_str())).collect());
        let mut service = make_service(&db);
        service.set_editor_artifacts(true);
        service.analyze().unwrap();
        let capacity = service.editor_files.capacity();
        let file_ids = paths.each_ref().map(|path| FileId::new(path.as_bytes()));

        for (return_type, value) in [("int", "2"), ("float", "2.0"), ("float", "3.0")] {
            for (name, file_id) in names.iter().zip(file_ids) {
                db.update(
                    file_id,
                    Cow::Owned(format!("<?php function {name}(): {return_type} {{ return {value}; }}").into_bytes()),
                );
            }
            service.update_database(db.read_only());
            service.analyze_incremental(Some(&file_ids)).unwrap();
            assert_eq!(service.editor_files.len(), names.len());
            assert_eq!(service.editor_files.capacity(), capacity);
        }
    }

    fn assert_borrowed_issues(service: &IncrementalAnalysisService, expected: IssueCollection) {
        let borrowed = IssueCollection::from(service.issue_collections().flat_map(IssueCollection::iter).cloned());
        assert_eq!(borrowed.sorted(), expected.sorted());
        if service.external_symbol_references.is_empty() && service.late_symbol_references.is_empty() {
            assert!(service.symbol_references.is_none(), "native references must not have a second owner");
        }
        if service.late_symbol_references.is_empty() {
            for state in service.file_states.values() {
                assert!(Arc::ptr_eq(&state.analysis_issues, &state.unreconciled_analysis_issues));
            }
        }
    }

    #[test]
    fn test_borrowed_issues_match_owned_results_across_edits() {
        let base = "<?php\nclass Base { public function run(): int { return 1; } }\n";
        let child = "<?php\nclass Child extends Base {
            public function run(): string { return 'ok'; }
            private function unused(): void {}
        }\n";
        let ignored = "<?php\n// @mago-ignore analysis:non-existent-function\nmissing_ignored();\n";
        let missing = "<?php\nmissing_reported();\n";
        let base_id = FileId::new(b"src/Base.php");
        let child_id = FileId::new(b"src/Child.php");
        let ignored_id = FileId::new(b"src/Ignored.php");
        let missing_id = FileId::new(b"src/Missing.php");
        let mut db = make_database(vec![
            ("src/Base.php", base),
            ("src/Child.php", child),
            ("src/Ignored.php", ignored),
            ("src/Missing.php", missing),
        ]);
        let mut owned = make_watch_service(&db);
        let mut borrowed = make_watch_service(&db);
        assert!(borrowed.last_issues().is_none());
        borrowed.analyze_without_collecting().unwrap();
        assert_borrowed_issues(&borrowed, owned.analyze().unwrap().issues);
        assert!(borrowed.get_file_diagnostics(&ignored_id).unwrap().is_empty());
        assert!(!borrowed.get_file_diagnostics(&missing_id).unwrap().is_empty());

        let unchanged = Arc::clone(&borrowed.file_states[&missing_id].analysis_issues);
        borrowed.analyze_incremental_without_collecting(Some(&[])).unwrap();
        assert_borrowed_issues(&borrowed, owned.analyze_incremental(Some(&[])).unwrap().issues);
        assert!(Arc::ptr_eq(&unchanged, &borrowed.file_states[&missing_id].analysis_issues));

        for source in [
            "<?php\nclass Base { public function run(): int { return 2; } }\n",
            "<?php\nclass Base { public function run(): string { return 'ok'; } }\n",
        ] {
            db.update(base_id, Cow::Owned(source.as_bytes().to_vec()));
            owned.update_database(db.read_only());
            borrowed.update_database(db.read_only());
            borrowed.analyze_incremental_without_collecting(Some(&[base_id])).unwrap();
            assert_borrowed_issues(&borrowed, owned.analyze_incremental(Some(&[base_id])).unwrap().issues);
            let mut fresh = make_watch_service(&db);
            assert_borrowed_issues(&borrowed, fresh.analyze().unwrap().issues);
            assert!(borrowed.get_file_diagnostics(&child_id).is_some());
        }

        borrowed.set_editor_artifacts(true);
        owned.set_editor_artifacts(true);
        borrowed.analyze_incremental_without_collecting(Some(&[])).unwrap();
        assert_borrowed_issues(&borrowed, owned.analyze_incremental(Some(&[])).unwrap().issues);
        assert!(borrowed.editor_file(child_id).is_some());

        assert!(db.delete(base_id));
        assert!(db.delete(missing_id));
        owned.update_database(db.read_only());
        borrowed.update_database(db.read_only());
        borrowed.analyze_incremental_without_collecting(Some(&[base_id, missing_id])).unwrap();
        assert_borrowed_issues(&borrowed, owned.analyze_incremental(Some(&[base_id, missing_id])).unwrap().issues);
        assert_borrowed_issues(&borrowed, make_watch_service(&db).analyze().unwrap().issues);
        assert!(borrowed.get_file_diagnostics(&missing_id).is_none());
        assert!(borrowed.editor_file(base_id).is_none());
    }

    #[test]
    fn test_borrowed_issues_restore_unused_members_after_late_references_clear() {
        use mago_codex::reference::ReferenceOrigin;
        use mago_word::word;

        let source = "<?php\nclass Example {
            private int $unused = 1;
            private int $written = 1;
            public function write(): void { $this->written = 2; }
            private function unused(): void {}
        }\n";
        let file_id = FileId::new(b"src/Example.php");
        let db = make_database(vec![("src/Example.php", source)]);
        let mut service = make_watch_service(&db);
        service.analyze_without_collecting().unwrap();
        let original_issues = service.last_issues().unwrap();
        let original_references = service.symbol_references.clone();
        for code in ["unused-method", "unused-property", "write-only-property"] {
            assert!(original_issues.iter().any(|issue| issue.code.as_deref() == Some(code)), "Missing {code}");
        }
        let cached = Arc::clone(&service.file_states[&file_id].unreconciled_analysis_issues);

        let mut late = SymbolReferences::new();
        let file = word(b"src/Hook.php");
        late.add_file_reference_to_class_member(file, (word(b"example"), word(b"unused")), false);
        for property in [b"$unused".as_slice(), b"$written".as_slice()] {
            let member = (word(b"example"), word(property));
            late.add_file_reference_to_class_member(file, member, false);
            late.add_property_read_reference(ReferenceOrigin::File(file), member);
        }
        let mut combined = service.symbol_references().clone();
        combined.extend(late.clone());
        service.symbol_references = Some(combined);
        service.late_symbol_references = late;
        service.refresh_late_reference_issues();
        let expected = IssueCollection::from(
            original_issues
                .iter()
                .filter(|issue| {
                    !matches!(issue.code.as_deref(), Some("unused-method" | "unused-property" | "write-only-property"))
                })
                .cloned(),
        );
        assert_borrowed_issues(&service, expected);
        assert!(Arc::ptr_eq(&cached, &service.file_states[&file_id].unreconciled_analysis_issues));

        service.symbol_references = original_references;
        service.late_symbol_references = SymbolReferences::new();
        service.refresh_late_reference_issues();
        assert_borrowed_issues(&service, original_issues);
        assert!(Arc::ptr_eq(&cached, &service.file_states[&file_id].analysis_issues));
    }

    #[test]
    fn test_protected_method_called_by_ancestor_in_another_file() {
        let calling = "<?php\nabstract class Base {
            public function run(): mixed { return method_exists($this, 'resolve') ? $this->resolve() : null; }
        }\n";
        let silent = "<?php\nabstract class Base {
            public function run(): mixed { return null; }
        }\n";
        let child = "<?php\nfinal class Child extends Base {
            protected function resolve(): string { return 'ok'; }
        }\n";
        let base_id = FileId::new(b"src/Base.php");
        let mut db = make_database(vec![("src/Base.php", calling), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        let reports_unused_method =
            |issues: &IssueCollection| issues.iter().any(|issue| issue.code.as_deref() == Some("unused-method"));
        assert!(!reports_unused_method(&service.analyze().unwrap().issues));

        for (source, unused) in [(silent, true), (calling, false)] {
            db.update(base_id, Cow::Owned(source.as_bytes().to_vec()));
            service.update_database(db.read_only());
            assert_eq!(reports_unused_method(&service.analyze_incremental(Some(&[base_id])).unwrap().issues), unused);
        }
    }

    #[test]
    fn test_signature_edit_keeps_the_types_that_other_classes_in_the_file_inherit() {
        let source =
            "<?php\ninterface Contract { /** @return iterable<int, string> */ public function all(): iterable; }\n
            final class Kept implements Contract { public function all(): iterable { return ['a']; } }\n
            final class Edited { public function run(): int { return 1; } }\n
            function first(Kept $kept): string { foreach ($kept->all() as $value) { return $value; } return ''; }\n";
        let (contract, rest) = source.split_once("\n\n").unwrap();
        let rest = format!("<?php\n{rest}");
        let mut db = make_database(vec![("src/contract.php", contract), ("src/classes.php", &rest)]);
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();

        let id = FileId::new(b"src/classes.php");
        db.update(id, Cow::Owned(rest.replace("run(): int", "run(): float").into_bytes()));
        service.update_database(db.read_only());
        service.analyze_incremental(Some(&[id])).unwrap();
        assert_matches_full(&service, &db, "signature edit next to an inheriting class");
    }

    #[test]
    fn test_descendants_drop_the_docblock_types_that_their_ancestor_stops_declaring() {
        let contract = "<?php\ninterface Contract { /** @param list<int> $keys\n @return iterable<int, string> */ public function all(array $keys): iterable; }\n";
        let parent =
            "<?php\nabstract class Base implements Contract { /** @var list<int> */ public array $ids = []; }\n";
        let child = "<?php\nfinal class Child extends Base { public array $ids = [1];\n public function all(array $keys): iterable { foreach ($keys as $key) { yield $key => 'a'; } } }\n
            function first(Child $child): string { foreach ($child->all($child->ids) as $value) { return $value; } return ''; }\n";
        let mut db = make_database(vec![("src/a.php", contract), ("src/b.php", parent), ("src/c.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();

        for (name, source, from, to) in [
            ("src/a.php", contract, "function all", "function everything"),
            ("src/a.php", contract, "@return iterable<int, string>", ""),
            ("src/a.php", contract, "@param list<int> $keys", ""),
            ("src/b.php", parent, "$ids", "$names"),
            ("src/b.php", parent, "@var list<int>", ""),
            ("src/b.php", parent, "implements Contract", ""),
        ] {
            let id = FileId::new(name.as_bytes());
            for (step, edit) in [("edited", source.replace(from, to)), ("restored", source.to_string())] {
                db.update(id, Cow::Owned(edit.into_bytes()));
                service.update_database(db.read_only());
                service.analyze_incremental(Some(&[id])).unwrap();
                assert_matches_full(&service, &db, &format!("{name}: `{from}` {step}"));
            }
        }
    }

    #[test]
    fn test_docblock_and_import_edits_reach_the_files_that_use_the_declaration() {
        let library = "<?php\nnamespace Lib;\nuse Lib\\One\\Item;\n
            /** @var list<int> */\nconst IDS = [1];\n
            /** @return Item */\nfunction item(): object { return new Item(); }\n
            abstract class Model {\n
                /** @var list<int> */\npublic const array KEYS = [1];\n
                /** @var list<int> */\npublic array $ids = [1];\n
                public function __construct(\n/** @var list<int> */\npublic array $promoted = [1]) {}\n
                /** @return Item */\npublic function item(): object { return new Item(); }\n
            }\n
            enum Kind { /** @deprecated */\ncase Old;\n case New; }\n";
        let items = "<?php\nnamespace Lib\\One { final class Item { public int $value = 1; } }\n
            namespace Lib\\Two { final class Item { public string $value = ''; } }\n";
        let consumer = "<?php\nnamespace App;\nuse Lib\\Kind;\nuse Lib\\Model;\n
            function takes(int $value): int { return $value; }\n
            function run(Model $model): void {\n
                foreach ($model->ids as $id) { takes($id); }\n
                foreach ($model->promoted as $id) { takes($id); }\n
                foreach (Model::KEYS as $id) { takes($id); }\n
                foreach (\\Lib\\IDS as $id) { takes($id); }\n
                takes($model->item()->value);\n
                takes(\\Lib\\item()->value);\n
                echo Kind::Old->name;\n
            }\n";
        let mut db = make_database(vec![("src/lib.php", library), ("src/items.php", items), ("src/app.php", consumer)]);
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();

        let id = FileId::new(b"src/lib.php");
        let mut edits: Vec<_> =
            library.match_indices("list<int>").map(|(at, from)| (at, from, "list<string>")).collect();
        edits.push((library.find("One\\Item").unwrap(), "One\\Item", "Two\\Item"));
        edits.push((library.find("@deprecated").unwrap(), "@deprecated", ""));
        for (at, from, to) in edits {
            let edited = format!("{}{to}{}", &library[..at], &library[at + from.len()..]);
            for (step, source) in [("edited", edited.as_str()), ("restored", library)] {
                db.update(id, Cow::Owned(source.as_bytes().to_vec()));
                service.update_database(db.read_only());
                service.analyze_incremental(Some(&[id])).unwrap();
                assert_matches_full(&service, &db, &format!("`{from}` at {at} {step}"));
            }
        }
    }

    #[test]
    fn test_classes_named_only_by_a_docblock_reach_the_files_that_use_the_declaration() {
        let files = [
            (
                "src/Node.php",
                "<?php\nnamespace App;\n/** @inheritors Leaf|Branch */\ninterface Node { public function first(): ?Node; }\n
                    final class Leaf implements Node { public function first(): ?Node { return null; } }\n",
            ),
            (
                "src/Branch.php",
                "<?php\nnamespace App;\nfinal class Branch implements Node { public function first(): ?Node { return new Leaf(); } }\n",
            ),
            ("src/Types.php", "<?php\nnamespace App;\n/** @type Id int */\nfinal class Types {}\n"),
            (
                "src/Holder.php",
                "<?php\nnamespace App;\n/** @import-type Id from Types */\nfinal class Holder { /** @return Id */\npublic function id() { return 1; } }\n",
            ),
            (
                "src/app.php",
                "<?php\nnamespace App;\nfunction takes(int $value): int { return $value; }\n
                    function calls(Node $node): ?Node { if ($node instanceof Leaf) { return null; } return $node->first(); }\n
                    function returns(Node $node): ?Node { if ($node instanceof Leaf) { return null; } return $node; }\n
                    function id(Holder $holder): int { return takes($holder->id()); }\n",
            ),
        ];
        let mut db = make_database(files.to_vec());
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();

        for (class, declaration, user) in
            [("Branch", "src/Branch.php", "src/Node.php"), ("Types", "src/Types.php", "src/Holder.php")]
        {
            for order in [[user, declaration], [declaration, user]] {
                for (from, to) in [(class, "Renamed"), ("Renamed", class)] {
                    for name in order {
                        let id = FileId::new(name.as_bytes());
                        let source = String::from_utf8(db.get(&id).unwrap().contents.to_vec()).unwrap();
                        db.update(id, Cow::Owned(source.replace(from, to).into_bytes()));
                        service.update_database(db.read_only());
                        service.analyze_incremental(Some(&[id])).unwrap();
                        assert_matches_full(&service, &db, &format!("{from} to {to} in {name}, order {order:?}"));
                    }
                }
            }
        }
    }

    #[test]
    fn test_editor_data_follows_members_that_an_edit_moves() {
        let library = "<?php\nnamespace App;\n
            enum Suit: string { case Clubs = 'c'; case Hearts = 'h'; }\n
            interface Limits { public const int MAX = 9; }\n
            /** @property int $magic\n * @method int call() */\n
            abstract class Base implements Limits {\n
                public const int LIMIT = 3;\n
                public string $name = '';\n
                public static int $count = 0;\n
                public function __construct(public readonly int $size) {}\n
                public function __get(string $name): int { return 1; }\n
                public function __call(string $name, array $arguments): int { return 1; }\n
                public function run(): int { return 1; }\n
                public static function make(): int { return 2; }\n
                final public function stop(int $now): void {}\n
            }\n
            abstract class Middle extends Base { public const int LIMIT = 5; }\n
            trait Helps { public function help(): int { return 1; } }\n";
        let user = "<?php\nnamespace App;\nfunction uses(Child $c, Suit $s): void {\n
            echo Suit::Hearts->value, Child::LIMIT, Child::MAX, Base::LIMIT, Limits::MAX, $c->name, Child::$count, $c->size;\n
            echo $c->run(), Child::make(), $c->help(), $c->magic, $c->call(), $s === Suit::Clubs;\n}\n";
        let mut db = make_database(vec![
            ("library.php", library),
            (
                "child.php",
                "<?php\nnamespace App;\nfinal class Child extends Middle { use Helps; public function stop(string $now): void {} }\n",
            ),
            ("user.php", user),
        ]);
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();

        let edits = [
            library.replace("enum", "\n\nenum"),
            library.replace('\n', "\r\n"),
            library.replace("public ", "/* 𝔘 */ public "),
            library.replace("case Clubs = 'c'; case Hearts = 'h';", "case Hearts = 'h'; case Clubs = 'c';"),
            library.replace("return 1;", "return 1 + 0;"),
            library
                .replace("trait Helps", "final class Added extends Base { public const int LIMIT = 4; }\ntrait Helps"),
            library.to_owned(),
        ];
        for (step, edit) in edits.into_iter().enumerate() {
            for (name, source) in [("library.php", edit), ("user.php", format!("{user}// {step}"))] {
                let id = FileId::new(name.as_bytes());
                db.update(id, Cow::Owned(source.into_bytes()));
                service.update_database(db.read_only());
                service.analyze_incremental(Some(&[id])).unwrap();
                assert_matches_full(&service, &db, &format!("step {step}, {name}"));
            }
        }
    }

    #[test]
    fn test_removed_symbols_match_full_analysis_in_files_that_depend_on_them() {
        let contract =
            "<?php\nnamespace App;\ninterface Contract { /** @return list<int> */ public function all(): array; }\n";
        let failure = "<?php\nnamespace App;\nfinal class Failure extends \\Exception {}\n";
        let helper = "<?php\nnamespace App;\nfunction helper(): int { return 1; }\nconst LIMIT = 3;\n";
        let base = "<?php\nnamespace App;\nabstract class Base implements Contract {}\n";
        let child = "<?php\nnamespace App;\nfinal class Child extends Base { public function all(): array { return [helper(), LIMIT]; } }\n";
        let consumer = "<?php\nnamespace App;\n/** @throws Failure */\nfunction consume(Contract $contract): int { return $contract->all()[0] ?? throw new Failure(); }\n
            function outer(): int { return consume(new Child()); }\n";
        let files = [
            ("src/Contract.php", contract),
            ("src/Failure.php", failure),
            ("src/helper.php", helper),
            ("src/Base.php", base),
            ("src/Child.php", child),
            ("src/consumer.php", consumer),
        ];
        let mut db = make_database(files.to_vec());
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();
        let check = |service: &mut IncrementalAnalysisService, db: &Database<'_>, id: FileId, step: &str| {
            service.update_database(db.read_only());
            service.analyze_incremental(Some(&[id])).unwrap_or_else(|error| panic!("[{step}] {error}"));
            assert_matches_full(service, db, step);
        };

        for (name, source) in files {
            let id = FileId::new(name.as_bytes());
            let renamed = source
                .replace("Contract {", "Agreement {")
                .replace("Failure ext", "Defect ext")
                .replace("helper()", "assist()");
            let moved = source.replace("namespace App;", "namespace Moved;");
            for (step, edit) in [("empty", ""), ("renamed", renamed.as_str()), ("moved", moved.as_str())] {
                db.update(id, Cow::Owned(edit.as_bytes().to_vec()));
                check(&mut service, &db, id, &format!("{name} {step}"));
                db.update(id, Cow::Owned(source.as_bytes().to_vec()));
                check(&mut service, &db, id, &format!("{name} restored after {step}"));
            }

            let copy = db.add(File::ephemeral(
                Cow::Owned(name.replace(".php", "Copy.php").into_bytes()),
                Cow::Owned(source.as_bytes().to_vec()),
            ));
            check(&mut service, &db, copy, &format!("{name} copied"));
            db.update(copy, Cow::Owned(source.replace("App;", "Other;").into_bytes()));
            check(&mut service, &db, copy, &format!("{name} copy renamed"));
            db.update(copy, Cow::Owned(source.as_bytes().to_vec()));
            check(&mut service, &db, copy, &format!("{name} copy duplicated again"));
            db.delete(copy);
            check(&mut service, &db, copy, &format!("{name} copy deleted"));
        }
    }

    #[test]
    fn test_this_calls_and_properties_that_no_descendant_declares_keep_other_files() {
        let base = |body: &str| format!("<?php\nabstract class Base {{ public function run(): mixed {{ {body} }} }}\n");
        let shared = |body: &str| format!("<?php\ntrait Shared {{ public function read(): mixed {{ {body} }} }}\n");
        let child = "<?php\nfinal class Child extends Base {
            use Shared;
            private int $kept = 1;
            protected function resolve(): string { return 'ok'; }
        }\n";
        let base_id = FileId::new(b"src/Base.php");
        let shared_id = FileId::new(b"src/Shared.php");
        let child_id = FileId::new(b"src/Child.php");
        let (base_source, shared_source) = (base("return null;"), shared("return null;"));
        let mut db = make_database(vec![
            ("src/Base.php", base_source.as_str()),
            ("src/Shared.php", shared_source.as_str()),
            ("src/Child.php", child),
        ]);
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();

        for (id, source, reused) in [
            (base_id, base("return $this->resol();"), true),
            (base_id, base("return $this->resolve();"), false),
            (base_id, base("return $this->resolver();"), false),
            (base_id, base("return $this->resolvers();"), true),
            (shared_id, shared("return $this->kep;"), true),
            (shared_id, shared("return $this->kept;"), false),
            (shared_id, shared("return $this->keptt;"), false),
        ] {
            let cached = Arc::clone(&service.file_states[&child_id].analysis_issues);
            db.update(id, Cow::Owned(source.clone().into_bytes()));
            service.update_database(db.read_only());
            service.analyze_incremental(Some(&[id])).unwrap();
            assert_matches_full(&service, &db, &source);
            assert_eq!(Arc::ptr_eq(&cached, &service.file_states[&child_id].analysis_issues), reused, "{source}");
        }
    }

    #[test]
    fn test_editor_data_retains_resolved_methods_and_replaces_changed_files() {
        let source = "<?php
            class Base {
                public function run(): void {}
                public function next(): self { return $this; }
                public static function make(): static { return new static(); }
            }
            class Child extends Base {
                public function probe(): void { self::make(); static::make(); parent::make(); $this->run(); }
            }
            class Other { public function run(): void {} }
            class Magic { public function __call(string $name, array $args): mixed { return null; } }
            function use_it(Child|Other $item, Magic $magic, Base $base): void {
                $item->run();
                $name = 'run'; $item->$name();
                $magic->missing();
                $f = fn() => $item->run();
                $base->next()->run();
            }
        ";
        let file_id = FileId::new(b"src/main.php");
        let mut db = make_database(vec![("src/main.php", source)]);
        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed");
        assert!(service.editor_file(file_id).is_none());
        service.set_editor_artifacts(true);
        service.analyze_incremental(None).expect("Editor capture failed");
        let data = Arc::clone(service.editor_file(file_id).expect("Missing editor data"));
        let offset = source.find("$item->run()").unwrap() as u32 + 7;
        let union_targets: Vec<_> = data.methods.iter().filter(|row| row.selector_span.0 == offset).collect();
        assert_eq!(union_targets.len(), 2);
        assert!(union_targets.iter().any(|row| {
            row.receiver_class.as_bytes() == b"Child" && row.method.get_class_name().as_bytes() == b"base"
        }));
        assert!(union_targets.iter().all(|row| {
            let span = row.declaration.expect("Missing declaration");
            &source.as_bytes()[span.start.offset as usize..span.end.offset as usize] == b"run"
                && !row.dynamic
                && !row.magic
                && !row.uncertain
        }));
        assert!(data.methods.iter().any(|row| row.dynamic));
        assert!(data.methods.iter().any(|row| row.magic && row.method.get_method_name().as_bytes() == b"__call"));
        assert_eq!(data.methods.iter().filter(|row| row.static_access).count(), 3);
        let chained = source.find("->next()->run").unwrap() as u32 + 10;
        assert!(data.methods.iter().any(|row| row.selector_span.0 == chained));
        let arrow = source.find("fn() => $item->run").unwrap() as u32 + 15;
        assert_eq!(data.methods.iter().filter(|row| row.selector_span.0 == arrow).count(), 2);
        assert!(!data.expression_classes.is_empty());
        service.analyze_incremental(None).expect("Unchanged analysis failed");
        assert!(Arc::ptr_eq(&data, service.editor_file(file_id).unwrap()));
        db.update(file_id, Cow::Owned(source.replace("$item->run();", "$item->missing();").into_bytes()));
        service.update_database(db.read_only());
        service.analyze_incremental(Some(&[file_id])).expect("Changed analysis failed");
        let changed = service.editor_file(file_id).unwrap();
        assert!(!Arc::ptr_eq(&data, changed));
        assert!(changed.methods.iter().all(|row| row.selector_span.0 != offset));
        service.update_database(make_database(vec![]).read_only());
        service.analyze_incremental(None).expect("Deletion analysis failed");
        assert!(service.editor_file(file_id).is_none());
        service.set_editor_artifacts(false);
        assert!(service.editor_files.is_empty());
    }

    #[test]
    fn test_editor_members_keep_targets_spans_and_memoized_reads() {
        use mago_analyzer::artifacts::editor::MemberKind;

        let source = "<?php
            class Base {
                public int $value = 1;
                public static int $shared = 1;
                public const FLAG = 1, OTHER = 2;
            }
            class Child extends Base {
                public function probe(): void {
                    self::$shared; static::$shared; parent::$shared; parent::$shared;
                    self::FLAG; static::FLAG; parent::FLAG;
                }
            }
            class Other { public int $value = 2; }
            /** @property int $ghost */
            class Magic {
                public function __get(string $name): mixed { return null; }
                public function __set(string $name, mixed $value): void {}
            }
            enum Status { case Ready; }
            function use_it(Child|Other $item, ?Child $nullable, Child $child, Magic $magic, Child|Status $unknown): void {
                $item->value; $item->value;
                $unknown->value; $unknown->value;
                $nullable?->value;
                $child->value = 3; $child->value;
                Child::$shared = 4; Child::$shared; Child::$shared;
                $name = 'value'; $item->$name; $item->$name;
                $magic->ghost; $magic->ghost; $magic->ghost = 1;
                $magic->missing; $magic->missing;
                Child::FLAG; Base::FLAG; Child::OTHER;
                Child::{'FLAG'}; Status::Ready;
                $f = fn() => $item->value;
            }
        ";
        let file_id = FileId::new(b"src/main.php");
        let db = make_database(vec![("src/main.php", source)]);
        let mut service = make_service(&db);
        service.set_editor_artifacts(true);
        service.analyze().expect("Member analysis failed");
        let data = service.editor_file(file_id).expect("Missing editor data");
        let rows = |text: &str, selector: &str| {
            let start = (source.find(text).unwrap() + text.rfind(selector).unwrap()) as u32;
            data.members.iter().filter(move |row| row.selector_span.0 == start).collect::<Vec<_>>()
        };
        for text in ["$item->value", "$item->value; $item->value", "fn() => $item->value"] {
            let targets = rows(text, "value");
            assert_eq!(targets.len(), 2, "{text}");
            assert!(targets.iter().all(|row| row.kind == MemberKind::Property && !row.uncertain && !row.write));
            assert!(targets.iter().any(|row| row.lookup_class.is_some_and(|class| class.as_bytes() == b"Child")));
            assert_ne!(targets[0].declaration, targets[1].declaration);
        }
        let nullable = rows("$nullable?->value", "value");
        assert_eq!(nullable.len(), 1);
        assert!(!nullable[0].uncertain);
        for text in ["$unknown->value", "$unknown->value; $unknown->value"] {
            let targets = rows(text, "value");
            assert!(!targets.is_empty());
            assert!(targets.iter().all(|row| row.uncertain));
        }
        assert!(rows("$child->value =", "value")[0].write);
        assert!(!rows("$child->value = 3; $child->value", "value")[0].write);
        for text in [
            "self::$shared",
            "static::$shared",
            "parent::$shared",
            "parent::$shared; parent::$shared",
            "Child::$shared; Child::$shared",
        ] {
            let targets = rows(text, "$shared");
            assert_eq!(targets.len(), 1, "{text}");
            assert!(targets[0].static_access && !targets[0].write && !targets[0].uncertain);
        }
        assert!(rows("Child::$shared =", "$shared")[0].write);
        for text in ["$item->$name", "$item->$name; $item->$name"] {
            let targets = rows(text, "$name");
            assert_eq!(targets.len(), 2);
            assert!(targets.iter().all(|row| row.dynamic));
        }
        for text in [
            "$magic->ghost",
            "$magic->ghost; $magic->ghost",
            "$magic->ghost =",
            "$magic->missing",
            "$magic->missing; $magic->missing",
        ] {
            let selector = if text.contains("ghost") { "ghost" } else { "missing" };
            let targets = rows(text, selector);
            assert_eq!(targets.len(), 1, "{text}");
            assert!(targets[0].magic);
        }
        let inherited = rows("Child::FLAG", "FLAG")[0];
        for text in ["Base::FLAG", "self::FLAG", "static::FLAG", "parent::FLAG"] {
            assert_eq!(rows(text, "FLAG")[0].declaration, inherited.declaration);
        }
        assert_eq!(inherited.kind, MemberKind::ClassConstant);
        assert!(rows("Child::{'FLAG'}", "{'FLAG'}")[0].dynamic);
        assert_eq!(rows("Status::Ready", "Ready")[0].kind, MemberKind::EnumCase);
        for row in data.members.iter().filter(|row| !row.magic && !row.dynamic && !row.uncertain) {
            let declaration = row.declaration.expect("Missing declaration");
            assert_eq!(
                &source.as_bytes()[declaration.start.offset as usize..declaration.end.offset as usize],
                row.name.as_bytes()
            );
            assert!(!source.as_bytes()[row.receiver_span.0 as usize..row.receiver_span.1 as usize].is_empty());
        }
        assert!(data.members.is_sorted_by_key(|row| row.selector_span));
    }

    fn check_editor_member_memoization(source: &str) -> Arc<EditorFileData> {
        let file_id = FileId::new(b"src/main.php");
        let db = make_database(vec![("src/main.php", source)]);
        let mut cached = make_service(&db);
        cached.set_editor_artifacts(true);
        let cached_result = cached.analyze().expect("Cached analysis failed");
        let data = Arc::clone(cached.editor_file(file_id).expect("Missing cached editor data"));
        let mut fresh = make_service(&db);
        fresh.set_editor_artifacts(true);
        fresh.settings.memoize_properties = false;
        fresh.analyze().expect("Fresh analysis failed");
        let signature = |data: &EditorFileData| {
            data.members
                .iter()
                .map(|row| {
                    (
                        row.selector_span,
                        row.receiver_span,
                        row.kind,
                        row.name,
                        row.declaration,
                        row.static_access,
                        row.dynamic,
                        row.write,
                        row.magic,
                        row.uncertain,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(signature(&data), signature(fresh.editor_file(file_id).unwrap()));
        let plain_result = make_service(&db).analyze().expect("Plain analysis failed");
        assert_eq!(diff_issues(&cached_result.issues, &plain_result.issues), (vec![], vec![]));
        data
    }

    #[test]
    fn test_editor_members_keep_cached_receiver_chains() {
        let source = "<?php
            class Leaf { public int $value = 1; public static int $shared = 1; }
            class OtherLeaf { public int $value = 2; }
            class Box {
                public Leaf $child;
                public static Leaf $one;
                /** @var list<Leaf> */ public array $items = [];
                /** @var array{left: Leaf, right: OtherLeaf} */ public array $keyed = [];
            }
            function reads(Box $box, ?Box $nullable): void {
                $box->child->value; $box->child->value;
                $nullable?->child?->value; $nullable?->child?->value;
                $box->child::$shared; $box->child::$shared;
                Box::$one->value; Box::$one->value;
                $box->items[0]->value; $box->items[0]->value;
                $box->keyed['left']->value; $box->keyed['left']->value;
                $box->keyed['right']->value; $box->keyed['right']->value;
            }
        ";
        let data = check_editor_member_memoization(source);
        for (expression, selector) in [
            ("$box->child->value", "child"),
            ("$nullable?->child?->value", "child"),
            ("$box->child::$shared", "child"),
            ("Box::$one->value", "$one"),
            ("$box->items[0]->value", "items"),
            ("$box->keyed['left']->value", "keyed"),
            ("$box->keyed['right']->value", "keyed"),
        ] {
            for (start, _) in source.match_indices(expression) {
                let offset = (start + expression.find(selector).unwrap()) as u32;
                assert_eq!(data.members.iter().filter(|row| row.selector_span.0 == offset).count(), 1, "{expression}");
            }
        }
    }

    #[test]
    fn test_editor_members_keep_cached_requirement_and_mixin_targets() {
        let source = "<?php
            class Base { public int $value = 1; public static int $shared = 1; }
            interface Contract { public int $contract { get; } }
            /** @require-extends Base */
            trait RequiredBase {
                public function reads(): void {
                    $this->value; $this->value;
                    self::$shared; self::$shared;
                }
            }
            /** @require-implements Contract */
            trait RequiredContract { public function reads(): void { $this->contract; $this->contract; } }
            class Getter { public function __get(string $name): mixed { return null; } }
            /** @property-read int $secret */
            class Source { private string $secret = ''; }
            /** @mixin Base */
            class Mixin extends Getter {}
            /** @mixin Source */
            class MagicMixin extends Getter {}
            /**
             * @template T of object
             * @mixin T
             */
            class GenericMixin extends Getter {}
            /** @param GenericMixin<Base> $generic */
            function reads(Mixin $mixin, MagicMixin $magic, GenericMixin $generic): void {
                $mixin->value; $mixin->value;
                $magic->secret; $magic->secret;
                $generic->value; $generic->value;
            }
        ";
        let data = check_editor_member_memoization(source);
        assert!(!data.members.is_empty());
        assert!(
            data.members.iter().filter(|row| !row.magic).all(|row| row.declaration.is_some() && !row.uncertain),
            "{:?}",
            data.members
        );
        let magic: Vec<_> = data.members.iter().filter(|row| row.magic).collect();
        assert_eq!(magic.len(), 2);
        assert!(
            magic.iter().all(|row| row.name.as_bytes() == b"$secret" && row.declaration.is_none() && row.uncertain)
        );
        assert_eq!(data.members.iter().filter(|row| row.name.as_bytes() == b"$contract").count(), 2);
        assert_eq!(data.members.iter().filter(|row| row.static_access).count(), 2);
    }

    fn diff_issues(a: &IssueCollection, b: &IssueCollection) -> (Vec<String>, Vec<String>) {
        let sig = |i: &Issue| -> String {
            let span_info = i
                .annotations
                .iter()
                .find(|ann| ann.kind == mago_reporting::AnnotationKind::Primary)
                .map(|ann| format!("{:?}:{:?}", ann.span.file_id, ann.span.start))
                .unwrap_or_default();
            format!("{}:{}:{}", i.code.as_deref().unwrap_or("?"), span_info, i.message)
        };

        let sigs_a: std::collections::HashSet<String> = a.iter().map(sig).collect();
        let sigs_b: std::collections::HashSet<String> = b.iter().map(sig).collect();

        let only_a: Vec<_> = sigs_a.difference(&sigs_b).cloned().collect();
        let only_b: Vec<_> = sigs_b.difference(&sigs_a).cloned().collect();

        (only_a, only_b)
    }

    #[test]
    fn scan_only_keeps_metadata_current_and_skips_body_analysis() {
        let mut database = make_database(vec![
            ("base.php", "<?php class Base { function run(): int { return missing(); } }"),
            ("child.php", "<?php class Child extends Base {}"),
        ]);
        let mut service = make_service(&database);
        service.set_scan_only(true);
        service.set_editor_artifacts(true);
        let result = service.analyze().unwrap();
        assert!(result.issues.is_empty());
        assert!(service.codebase().get_declaring_method(b"Child", b"run").is_some());
        let file = FileId::new(b"base.php");
        assert!(service.analyze_file(file).is_empty());
        assert!(service.analyze_file_with_artifacts(file).is_none());
        assert!(service.editor_file(file).is_none());

        database.update(file, Cow::Borrowed(b"<?php class Base { function next(): string { return missing(); } }"));
        service.update_database(database.read_only());
        assert!(service.analyze_incremental(Some(&[file])).unwrap().issues.is_empty());
        assert!(service.codebase().get_declaring_method(b"Child", b"run").is_none());
        assert!(service.codebase().get_declaring_method(b"Child", b"next").is_some());

        service.set_scan_only(false);
        assert!(
            service
                .analyze_incremental(Some(&[]))
                .unwrap()
                .issues
                .iter()
                .any(|issue| { issue.code.as_deref() == Some("non-existent-function") })
        );
        assert!(service.editor_file(file).is_some());
    }

    #[test]
    fn failed_updates_discard_analysis_and_retry_without_new_changes() {
        use std::sync::atomic::AtomicBool;
        use std::sync::atomic::Ordering;
        use std::sync::{Mutex, Weak};

        use mago_analyzer::plugin::PluginError;
        use mago_analyzer::plugin::context::HookContext;
        use mago_analyzer::plugin::hook::{HookAction, HookResult, ProgramHook};
        use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
        use mago_syntax::cst::Program;

        struct FailingHook {
            fail: Arc<AtomicBool>,
            previous_editor: Arc<Mutex<Option<Weak<EditorFileData>>>>,
        }

        impl Provider for FailingHook {
            fn meta() -> &'static ProviderMeta {
                static META: ProviderMeta = ProviderMeta::new("test::failure", "Failure", "Fail an analysis pass");
                &META
            }
        }

        impl ProgramHook for FailingHook {
            fn before_program(
                &self,
                _file: &File,
                _program: &Program<'_>,
                _context: &mut HookContext<'_, '_>,
            ) -> HookResult<HookAction> {
                let previous =
                    self.previous_editor.lock().map_err(|error| PluginError::Internal { reason: error.to_string() })?;
                if previous.as_ref().is_some_and(|previous| previous.upgrade().is_some()) {
                    return Err(PluginError::Internal {
                        reason: "full analysis retained the old generation".to_string(),
                    });
                }

                if self.fail.load(Ordering::Relaxed) {
                    return Err(PluginError::Internal { reason: "test failure".to_string() });
                }

                Ok(HookAction::Continue)
            }
        }

        for (full, contents, class, method) in [
            (true, "<?php class After { function next(): string { return missing_after(); } }", "After", "next"),
            (false, "<?php class Before { function run(): int { return missing_after(); } }", "Before", "run"),
            (false, "<?php class Before { function next(): string { return missing_after(); } }", "Before", "next"),
        ] {
            let mut database =
                make_database(vec![("a.php", "<?php class Before { function run(): int { return missing(); } }")]);
            let fail = Arc::new(AtomicBool::new(false));
            let previous_editor = Arc::new(Mutex::new(None));
            let mut plugins = PluginRegistry::with_library_providers();
            plugins.register_program_hook(FailingHook {
                fail: Arc::clone(&fail),
                previous_editor: Arc::clone(&previous_editor),
            });

            let mut service = make_service(&database);
            service.plugin_registry = Arc::new(plugins);
            service.set_editor_artifacts(true);
            assert!(!service.analyze().unwrap().issues.is_empty());
            let file = FileId::new(b"a.php");
            let old_editor = Arc::downgrade(service.editor_file(file).unwrap());
            if full {
                *previous_editor.lock().unwrap() = Some(Weak::clone(&old_editor));
            }

            let base = Arc::clone(&service.base_codebase);
            let base_references = Arc::clone(&service.base_symbol_references);
            let plugins = Arc::clone(&service.plugin_registry);

            database.update(file, Cow::Owned(contents.as_bytes().to_vec()));
            service.update_database(database.read_only());
            fail.store(true, Ordering::Relaxed);
            let error = if full { service.analyze() } else { service.analyze_incremental(Some(&[file])) }.unwrap_err();
            assert!(error.to_string().contains("test failure"));
            assert!(!service.is_initialized());
            assert!(service.needs_full_rebuild);
            assert!(!service.scan_only);
            assert!(service.last_issues().is_none());
            assert!(service.codebase_issues.is_empty());
            assert!(service.lifecycle_issues.is_empty());
            assert!(service.file_states.is_empty());
            assert!(service.codebase().get_class_like(b"Before").is_none());
            assert!(service.codebase().get_class_like(b"After").is_none());
            assert!(service.symbol_references().is_empty());
            assert!(service.external_symbol_references.is_empty());
            assert!(service.late_symbol_references.is_empty());
            assert!(service.analysis_snapshots.is_empty());
            assert!(service.codebase_scan_plan.is_none());
            assert!(service.codebase_scan_files.is_empty());
            assert!(old_editor.upgrade().is_none());
            assert!(service.editor_artifacts);
            assert!(Arc::ptr_eq(&base, &service.base_codebase));
            assert!(Arc::ptr_eq(&base_references, &service.base_symbol_references));
            assert!(Arc::ptr_eq(&plugins, &service.plugin_registry));

            fail.store(false, Ordering::Relaxed);
            let retried = service.analyze_incremental(Some(&[])).unwrap();
            let fresh = make_service(&database).analyze().unwrap();
            assert_eq!(retried.issues.sorted(), fresh.issues.sorted());
            assert!(service.is_initialized());
            assert!(!service.needs_full_rebuild);
            assert!(service.codebase().get_declaring_method(class.as_bytes(), method.as_bytes()).is_some());
            assert!(service.editor_file(file).is_some());
        }
    }

    #[test]
    fn test_initial_analysis_runs_successfully() {
        let db = make_database(vec![(
            "src/main.php",
            "<?php\nfunction greet(string $name): string { return 'Hello ' . $name; }\n",
        )]);

        let mut service = make_service(&db);
        service.analyze().expect(
            "Initial analysis failed when it should have succeeded. Check that the parser and analyzer can handle basic PHP code."
        );
        assert!(service.is_initialized());
    }

    #[test]
    fn test_incremental_no_change_returns_same_result() {
        let db = make_database(vec![
            ("src/a.php", "<?php\nfunction foo(): int { return 42; }\n"),
            ("src/b.php", "<?php\nfunction bar(): string { return 'hello'; }\n"),
        ]);

        let mut service = make_service(&db);
        let initial = service.analyze().expect("Full analysis failed.");

        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        assert_eq!(initial.issues.len(), incremental.issues.len());
    }

    #[test]
    fn test_incremental_after_body_change_matches_full() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction get_value(): int { return 42; }\n"),
            ("src/b.php", "<?php\nfunction use_value(): int { return get_value(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(FileId::new(b"src/a.php"), Cow::Owned(b"<?php\nfunction get_value(): int { return 99; }\n".to_vec()));

        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Incremental and full analysis produced different issues.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_after_signature_change_matches_full() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction compute(): int { return 1; }\n"),
            ("src/b.php", "<?php\nfunction caller(): int { return compute(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(
            FileId::new(b"src/a.php"),
            Cow::Owned(b"<?php\nfunction compute(): string { return 'hello'; }\n".to_vec()),
        );

        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "After signature change, incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn inherited_population_references_match_fresh_analysis() {
        use mago_codex::reference::{ReferenceOrigin, SymbolReferenceKind};
        use mago_word::{empty_word, word};

        let prelude = File::new(
            Cow::Borrowed(b"prelude.php"),
            FileType::Builtin,
            None,
            Cow::Borrowed(
                b"<?php
                class BuiltinBound {} class TraitBound {}
                /**
                 * @template T of BuiltinBound
                 * @mixin T
                 */
                class GenericBase {}
                /** @mixin TraitBound */
                trait SharedMixin {}",
            ),
        );

        let arena = LocalArena::new();
        let program = parse_file_with_settings(&arena, &prelude, ParserSettings::default());
        let names = NameResolver::new(&arena).resolve(program);
        let mut base = scan_program(&arena, &prelude, program, &names, Settings::default().version);
        let mut base_references = SymbolReferences::new();
        populate_codebase(&mut base, &mut base_references, WordSet::default(), HashSet::default());
        let make = |database: &Database<'_>| {
            IncrementalAnalysisService::new(
                database.read_only(),
                base.clone(),
                base_references.clone(),
                Settings::default(),
                ParserSettings::default(),
                Arc::clone(&PLUGIN_REGISTRY),
            )
        };

        let child = || {
            File::new(
                Cow::Borrowed(b"vendor/child.php"),
                FileType::Vendored,
                None,
                Cow::Borrowed(
                    b"<?php
                /**
                 * @template Own of OwnBound
                 * @mixin OwnMixin
                 */
                class VendorChild extends GenericBase { use SharedMixin; }
                /** @extends GenericBase<OwnArgument> */
                class ExplicitChild extends GenericBase {}",
                ),
            )
        };

        let child_id = FileId::new(b"vendor/child.php");
        let mut database = make_database(vec![(
            "src/caller.php",
            "<?php
                class OwnBound {} class OwnMixin {} class OwnArgument extends BuiltinBound {}
                function consume(VendorChild $value): void {}",
        )]);

        database.add(prelude);
        database.add(child());
        let mut service = make(&database);
        service.analyze().unwrap();

        for present in [true, false, true, false, true] {
            if present {
                database.add(child());
            } else {
                assert!(database.delete(child_id));
            }

            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[child_id])).unwrap();
            let mut fresh = make(&database);
            fresh.analyze().unwrap();
            assert_eq!(service.native_symbol_references, fresh.native_symbol_references, "child present: {present}");
            if !present {
                continue;
            }

            let mut edges = HashSet::default();
            service.native_symbol_references.for_each_reference(|origin, target, kind| {
                if kind == SymbolReferenceKind::Signature
                    && let ReferenceOrigin::Symbol((owner, member)) = origin
                    && member.is_empty()
                {
                    edges.insert((owner, target.0));
                }
            });

            for (owner, target) in [
                ("genericbase", "builtinbound"),
                ("sharedmixin", "traitbound"),
                ("vendorchild", "genericbase"),
                ("vendorchild", "sharedmixin"),
                ("vendorchild", "ownbound"),
                ("vendorchild", "ownmixin"),
                ("explicitchild", "ownargument"),
            ] {
                assert!(edges.contains(&(word(owner), word(target))), "missing {owner} -> {target}");
            }

            for target in ["builtinbound", "traitbound"] {
                assert!(!edges.contains(&(word("vendorchild"), word(target))));
                let diff = CodebaseDiff::new().with_changed(HashSet::from_iter([(word(target), empty_word())]));
                let (invalid, _, _) = service.native_symbol_references.get_invalid_symbols(&diff).unwrap();
                assert!(invalid.contains(&(word("vendorchild"), empty_word())));
                assert!(invalid.contains(&(word("consume"), empty_word())));
            }
        }
    }

    #[test]
    fn removing_signature_type_restores_its_remaining_body_reference() {
        use mago_codex::reference::{ReferenceOrigin, SymbolReferenceKind};
        use mago_word::{empty_word, word};

        let mut database = make_database(vec![
            ("src/types.php", "<?php class First {} class Second {}"),
            (
                "src/caller.php",
                "<?php class Caller { public function run(First $value): object { return new First(); } }",
            ),
        ]);
        let mut service = make_service(&database);
        service.analyze().unwrap();
        let file = FileId::new(b"src/caller.php");

        for (parameter, body) in [("First", "First"), ("Second", "First"), ("Second", "Second")] {
            database.update(
                file,
                Cow::Owned(
                    format!(
                        "<?php class Caller {{ public function run({parameter} $value): object {{ return new {body}(); }} }}",
                    )
                    .into_bytes(),
                ),
            );

            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[file])).unwrap();
            let mut fresh = make_service(&database);
            fresh.analyze().unwrap();
            assert_eq!(service.native_symbol_references, fresh.native_symbol_references);

            let mut first_is_body = false;
            service.native_symbol_references.for_each_reference(|origin, target, kind| {
                if origin == ReferenceOrigin::Symbol((word("caller"), word("run")))
                    && target == (word("first"), empty_word())
                    && kind == SymbolReferenceKind::Body
                {
                    first_is_body = true;
                }
            });
            assert_eq!(first_is_body, parameter != "First" && body == "First");
        }
    }

    #[test]
    fn top_level_body_edits_replace_reference_graph() {
        let mut database = make_database(vec![
            ("src/types.php", "<?php class SignatureType {} class First {} class Second {}"),
            ("src/caller.php", "<?php function read_value(SignatureType $value): object { return new First(); }"),
        ]);

        let mut service = make_service(&database);
        service.analyze().unwrap();
        let caller = FileId::new(b"src/caller.php");
        for target in ["Second", "First", "Second"] {
            database.update(
                caller,
                Cow::Owned(
                    format!("<?php function read_value(SignatureType $value): object {{ return new {target}(); }}",)
                        .into_bytes(),
                ),
            );

            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[caller])).unwrap();
            let mut fresh = make_service(&database);
            fresh.analyze().unwrap();

            assert_eq!(service.native_symbol_references, fresh.native_symbol_references, "returning {target}");
        }
    }

    #[test]
    fn body_edits_preserve_other_declarations_with_the_same_reference_origin() {
        use mago_codex::reference::{ReferenceOrigin, SymbolReferenceKind};
        use mago_word::{empty_word, word};

        for (edited, untouched) in [
            (
                "<?php function same(): object { return new First(); }",
                "<?php class Same { public function run(): object { return new Target(); } }",
            ),
            (
                "<?php class Same { public function run(): object { return new First(); } }",
                "<?php function same(): object { return new Target(); }",
            ),
            ("<?php function same(): object { return new First(); }", "<?php /** @var Target */ const same = null;"),
        ] {
            let mut database = make_database(vec![
                ("src/types.php", "<?php class First {} class Second {} class Target {}"),
                ("src/edited.php", edited),
                ("src/untouched.php", untouched),
            ]);

            let mut service = make_service(&database);
            service.analyze().unwrap();
            let file = FileId::new(b"src/edited.php");
            for (target, removed) in [("Second", "first"), ("First", "second")] {
                database.update(file, Cow::Owned(edited.replace("First", target).into_bytes()));
                service.update_database(database.read_only());
                service.analyze_incremental(Some(&[file])).unwrap();
                let mut targets = WordSet::default();
                service.native_symbol_references.for_each_reference(|origin, target, kind| {
                    if origin == ReferenceOrigin::Symbol((word("same"), empty_word()))
                        && matches!(kind, SymbolReferenceKind::Body | SymbolReferenceKind::Signature)
                    {
                        targets.insert(target.0);
                    }
                });

                assert!(targets.contains(&word("target")), "unchanged declaration: {untouched}");
                assert!(!targets.contains(&word(removed)), "edited declaration: {edited}");
                let mut fresh = make_service(&database);
                fresh.analyze().unwrap();
                assert_eq!(service.native_symbol_references, fresh.native_symbol_references, "returning {target}");
            }
        }
    }

    #[test]
    fn dependency_updates_preserve_other_owners_of_unrelated_body_origins() {
        for (unrelated, other_owner) in [
            (
                "function same(): object { return new First(); }",
                "<?php class Same { public function run(): object { return new Target(); } }",
            ),
            (
                "class Same { public function run(): object { return new First(); } }",
                "<?php function same(): object { return new Target(); }",
            ),
            ("function same(): object { return new First(); }", "<?php /** @var Target */ const same = null;"),
        ] {
            let caller = format!("<?php {unrelated} function read_value(): object {{ return Factory::create(); }}");
            let mut database = make_database(vec![
                ("src/types.php", "<?php class First {} class Second {} class Target {}"),
                ("src/caller.php", &caller),
                ("src/other.php", other_owner),
            ]);

            let factory = |target: &str| {
                File::new(
                    Cow::Borrowed(b"vendor/factory.php"),
                    FileType::Vendored,
                    None,
                    Cow::Owned(format!(
                        "<?php class Factory {{ public static function create(): {target} {{ return new {target}(); }} }}",
                    ).into_bytes()),
                )
            };

            let file = database.add(factory("First"));
            let mut service = make_service(&database);
            service.analyze().unwrap();
            for target in ["Second", "First"] {
                database.add(factory(target));
                service.update_database(database.read_only());
                service.analyze_incremental(Some(&[file])).unwrap();
                let mut fresh = make_service(&database);
                fresh.analyze().unwrap();
                assert_eq!(service.native_symbol_references, fresh.native_symbol_references, "{unrelated}; {target}");
            }
        }
    }

    #[test]
    fn function_lifecycle_preserves_shared_builtin_reference_origins() {
        use mago_word::{empty_word, word};

        let prelude = File::new(
            Cow::Borrowed(b"prelude.php"),
            FileType::Builtin,
            None,
            Cow::Borrowed(b"<?php interface Ancestor {} interface Same extends Ancestor {}"),
        );

        let arena = LocalArena::new();
        let program = parse_file_with_settings(&arena, &prelude, ParserSettings::default());
        let names = NameResolver::new(&arena).resolve(program);
        let mut base = scan_program(&arena, &prelude, program, &names, Settings::default().version);
        let mut base_references = SymbolReferences::new();
        populate_codebase(&mut base, &mut base_references, WordSet::default(), HashSet::default());
        let make = |database: &Database<'_>| {
            IncrementalAnalysisService::new(
                database.read_only(),
                base.clone(),
                base_references.clone(),
                Settings::default(),
                ParserSettings::default(),
                Arc::clone(&PLUGIN_REGISTRY),
            )
        };

        let mut database = make_database(vec![("src/caller.php", "<?php function accept(Same $value): void {}")]);
        database.add(prelude);
        let mut service = make(&database);
        service.analyze().unwrap();
        let function = FileId::new(b"src/function.php");

        for source in [
            Some("<?php function same(): int { return 1; }"),
            Some("<?php function same(int $value): int { return $value; }"),
            None,
            Some("<?php function same(): int { return 1; }"),
            Some("<?php function other(): int { return 1; }"),
        ] {
            if let Some(source) = source {
                database.add(File::new(
                    Cow::Borrowed(b"src/function.php"),
                    FileType::Host,
                    None,
                    Cow::Owned(source.as_bytes().to_vec()),
                ));
            } else {
                assert!(database.delete(function));
            }

            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[function])).unwrap();
            let inherited = service.native_symbol_references.get_references_to_symbol((word("ancestor"), empty_word()));
            assert!(inherited.iter().any(|&&owner| owner == (word("same"), empty_word())), "{source:?}");
            let mut fresh = make(&database);
            fresh.analyze().unwrap();
            assert_eq!(service.native_symbol_references, fresh.native_symbol_references, "{source:?}");
        }
    }

    #[test]
    fn dependency_updates_replace_unchanged_host_body_references() {
        use mago_codex::reference::{ReferenceOrigin, SymbolReferenceKind};
        use mago_codex::symbol::SymbolIdentifier;
        use mago_word::{empty_word, word};

        fn caller_references(
            references: &SymbolReferences,
        ) -> Vec<(ReferenceOrigin, SymbolIdentifier, SymbolReferenceKind)> {
            let mut result = Vec::new();
            references.for_each_reference(|origin, target, kind| {
                if matches!(origin, ReferenceOrigin::Symbol((name, _)) if name == word("consumer") || name == word("read_value")) {
                    result.push((origin, target, kind));
                }
            });
            result.sort_unstable();
            result
        }

        let mut database = make_database(vec![
            (
                "src/types.php",
                "<?php
                class SignatureType {} class ClosureType {} class AbstractType {}
                class First { public int $value = 0; public function count(): int { return 1; } }
                class Second { public int $value = 0; public function count(): int { return 2; } }",
            ),
            (
                "src/caller.php",
                "<?php
                abstract class Consumer {
                    abstract public function contract(AbstractType $value): AbstractType;
                    public function read(SignatureType $value): int {
                        $callback = static fn (ClosureType $item): ClosureType => $item;
                        $item = Factory::create();
                        $item->value = 1;
                        return $item->value + $item->count();
                    }
                }
                function read_value(SignatureType $value): int { return Factory::create()->count(); }",
            ),
        ]);

        let dependency = FileId::new(b"vendor/factory.php");
        database.add(File::new(
            Cow::Borrowed(b"vendor/factory.php"),
            FileType::Vendored,
            None,
            Cow::Borrowed(b"<?php class Factory { public static function create(): First { return new First(); } }"),
        ));

        let mut service = make_service(&database);
        service.analyze().unwrap();

        for target in ["Second", "First", "Second", "First"] {
            database.update(
                dependency,
                Cow::Owned(format!(
                    "<?php class Factory {{ public static function create(): {target} {{ return new {target}(); }} }}",
                ).into_bytes()),
            );

            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[dependency])).unwrap();
            let mut fresh = make_service(&database);
            fresh.analyze().unwrap();

            let expected = caller_references(&fresh.native_symbol_references);
            assert!(expected.contains(&(
                ReferenceOrigin::Symbol((word("consumer"), word("contract"))),
                (word("abstracttype"), empty_word()),
                SymbolReferenceKind::Signature,
            )));
            assert!(expected.contains(&(
                ReferenceOrigin::Symbol((word("consumer"), empty_word())),
                (word("abstracttype"), empty_word()),
                SymbolReferenceKind::Body,
            )));
            assert_eq!(caller_references(&service.native_symbol_references), expected, "returning {target}");
        }
    }

    #[test]
    fn missing_function_lookups_follow_added_declarations() {
        for call in ["helper()", "(helper(...))()", "(helper(?))(1)"] {
            for (namespace, declaration_namespace) in
                [("", ""), ("namespace App;", ""), ("namespace App;", "namespace App;")]
            {
                let caller = format!("<?php {namespace} function caller(): int {{ return {call}; }}");
                let mut database = make_database(vec![("src/caller.php", &caller)]);
                let mut service = make_watch_service(&database);
                service.analyze().unwrap();
                let dependency = FileId::new(b"src/helper.php");

                for definition in [None, Some("int { return 1; }"), None, Some("string { return 'changed'; }")] {
                    if let Some(definition) = definition {
                        database.add(File::new(
                            Cow::Borrowed(b"src/helper.php"),
                            FileType::Host,
                            None,
                            Cow::Owned(
                                format!("<?php {declaration_namespace} function helper(int $value = 1): {definition}",)
                                    .into_bytes(),
                            ),
                        ));
                    } else {
                        database.delete(dependency);
                    }

                    service.update_database(database.read_only());
                    service.analyze_incremental(Some(&[dependency])).unwrap();
                    assert_matches_full(&service, &database, &format!("{namespace} {call}: {definition:?}"));
                    assert_eq!(
                        service
                            .collect_all_issues()
                            .iter()
                            .any(|issue| issue.code.as_deref() == Some("non-existent-function")),
                        definition.is_none(),
                        "{namespace} {call}: {definition:?}",
                    );
                }
            }
        }
    }

    #[test]
    fn namespaced_function_addition_replaces_global_fallback() {
        for call in ["helper()", "(helper(...))()", "(helper(?))(1)"] {
            let caller = format!("<?php namespace App; function caller(): int {{ return {call}; }}");
            let mut database = make_database(vec![
                ("src/caller.php", &caller),
                ("src/global.php", "<?php function helper(int $value = 1): string { return 'global'; }"),
            ]);

            let mut service = make_watch_service(&database);
            service.analyze().unwrap();
            let local = FileId::new(b"src/local.php");
            database.add(File::new(
                Cow::Borrowed(b"src/local.php"),
                FileType::Host,
                None,
                Cow::Borrowed(b"<?php namespace App; function helper(int $value = 1): int { return 1; }"),
            ));

            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[local])).unwrap();
            assert_matches_full(&service, &database, call);

            database.delete(local);
            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[local])).unwrap();
            assert_matches_full(&service, &database, call);
        }
    }

    #[test]
    fn test_incremental_after_file_deletion_matches_full() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction helper(): int { return 1; }\n"),
            ("src/b.php", "<?php\nfunction main_func(): int { return helper(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.delete(FileId::new(b"src/a.php"));

        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "After file deletion, incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn deleting_last_file_clears_analysis_state() {
        for incremental in [false, true] {
            let mut db =
                make_database(vec![("src/a.php", "<?php class Removed {} function gone(): int { return 'bad'; }")]);
            let mut service = make_service(&db);
            service.analyze().expect("Initial analysis failed.");
            assert!(!service.codebase.class_likes.is_empty());

            let id = FileId::new(b"src/a.php");
            db.delete(id);
            service.update_database(db.read_only());
            let result = if incremental { service.analyze_incremental(Some(&[id])) } else { service.analyze() }
                .expect("Analysis after deletion failed.");

            assert!(result.issues.is_empty());
            assert!(service.file_states.is_empty());
            assert!(service.analysis_snapshots.is_empty());
            assert!(service.codebase.class_likes.is_empty());
            assert!(service.codebase.function_likes.is_empty());
            assert!(service.collect_all_issues().is_empty());

            db.add(File::new(
                Cow::Borrowed(b"src/b.php"),
                FileType::Host,
                None,
                Cow::Borrowed(b"<?php new Removed();"),
            ));
            service.update_database(db.read_only());
            let result = service.analyze_incremental(None).expect("Analysis after addition failed.");
            assert!(!result.issues.is_empty());
            assert_matches_full(&service, &db, "last file removed then another added");
        }
    }

    #[test]
    fn test_incremental_after_file_addition_matches_full() {
        let mut db = make_database(vec![("src/a.php", "<?php\nfunction existing(): int { return 1; }\n")]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.add(File::new(
            Cow::Owned(b"src/b.php".to_vec()),
            FileType::Host,
            None,
            Cow::Owned(b"<?php\nfunction new_func(): int { return existing(); }\n".to_vec()),
        ));

        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis after file addition failed");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis after file addition failed");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "After file addition, incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_revert_matches_full() {
        let original_content = "<?php\nfunction get_value(): int { return 42; }\n";
        let modified_content = "<?php\nfunction get_value(): string { return 'hello'; }\n";

        let mut db = make_database(vec![
            ("src/a.php", original_content),
            ("src/b.php", "<?php\nfunction use_it(): int { return get_value(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(FileId::new(b"src/a.php"), Cow::Owned(modified_content.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("incremental analysis after modification failed");

        db.update(FileId::new(b"src/a.php"), Cow::Owned(original_content.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let reverted = service.analyze_incremental(None).expect("incremental analysis after revert failed");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("full analysis after revert failed");

        let (only_incr, only_full) = diff_issues(&reverted.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "After revert, incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_multiple_cycles_consistent() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction compute(int $x): int { return $x * 2; }\n"),
            ("src/b.php", "<?php\nfunction wrapper(): int { return compute(5); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(
            FileId::new(b"src/a.php"),
            Cow::Owned(b"<?php\nfunction compute(int $x): int { return $x * 3; }\n".to_vec()),
        );
        service.update_database(db.read_only());
        let cycle1 = service.analyze_incremental(None).expect("First incremental analysis failed");
        let cycle2 = service.analyze_incremental(None).expect("Second incremental analysis failed");

        db.update(
            FileId::new(b"src/a.php"),
            Cow::Owned(b"<?php\nfunction compute(int $x): string { return (string)($x * 3); }\n".to_vec()),
        );
        service.update_database(db.read_only());
        let cycle3 = service.analyze_incremental(None).expect("Third incremental analysis failed");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis after multiple cycles failed");

        let (only_incr, only_full) = diff_issues(&cycle3.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "After multiple cycles, incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );

        assert_eq!(cycle1.issues.len(), cycle2.issues.len(), "No-change cycle should produce same issue count");
    }

    #[test]
    fn test_incremental_class_inheritance_change() {
        let parent_v1 = concat!(
            "<?php\n",
            "class Animal {\n",
            "    public function speak(): string { return 'generic'; }\n",
            "}\n",
        );
        let child = concat!(
            "<?php\n",
            "class Dog extends Animal {\n",
            "    public function bark(): string { return $this->speak(); }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Animal.php", parent_v1), ("src/Dog.php", child)]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        let parent_v2 =
            concat!("<?php\n", "class Animal {\n", "    public function speak(): int { return 42; }\n", "}\n",);
        db.update(FileId::new(b"src/Animal.php"), Cow::Owned(parent_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis after class change failed");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis after class change failed");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Class inheritance change: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_type_error_introduced_and_fixed() {
        let a_valid = "<?php\nfunction get_count(): int { return 42; }\n";
        let b_code = "<?php\nfunction print_count(): void { echo get_count() + 1; }\n";

        let mut db = make_database(vec![("src/a.php", a_valid), ("src/b.php", b_code)]);

        let mut service = make_service(&db);
        let initial = service.analyze().expect("Initial analysis failed.");
        let initial_count = initial.issues.len();

        let a_broken = "<?php\nfunction get_count(): string { return 'not a number'; }\n";
        db.update(FileId::new(b"src/a.php"), Cow::Owned(a_broken.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let broken = service.analyze_incremental(None).expect("Incremental analysis after breaking change failed");

        let mut fresh_service = make_service(&db);
        let full_broken = fresh_service.analyze().expect("Full analysis after breaking change failed");
        let (only_incr, only_full) = diff_issues(&broken.issues, &full_broken.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Broken state: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );

        db.update(FileId::new(b"src/a.php"), Cow::Owned(a_valid.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let fixed = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service2 = make_service(&db);
        let full_fixed = fresh_service2.analyze().expect("Full analysis failed.");
        let (only_incr, only_full) = diff_issues(&fixed.issues, &full_fixed.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Fixed state: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );

        assert_eq!(initial_count, fixed.issues.len(), "After fix, issue count should match initial");
    }

    #[test]
    fn test_incremental_multiple_files_changed_simultaneously() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction alpha(): int { return 1; }\n"),
            ("src/b.php", "<?php\nfunction beta(): int { return 2; }\n"),
            ("src/c.php", "<?php\nfunction gamma(): int { return alpha() + beta(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        // Change both a.php and b.php at the same time
        db.update(FileId::new(b"src/a.php"), Cow::Owned(b"<?php\nfunction alpha(): string { return 'a'; }\n".to_vec()));
        db.update(FileId::new(b"src/b.php"), Cow::Owned(b"<?php\nfunction beta(): string { return 'b'; }\n".to_vec()));

        service.update_database(db.read_only());
        let incremental =
            service.analyze_incremental(None).expect("Incremental analysis after multiple simultaneous changes failed");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis after multiple simultaneous changes failed");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Multiple simultaneous changes: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_parse_error_recovery() {
        let mut db = make_database(vec![("src/a.php", "<?php\nfunction valid(): int { return 1; }\n")]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(FileId::new(b"src/a.php"), Cow::Owned(b"<?php\nfunction broken( { return 1; }\n".to_vec()));
        service.update_database(db.read_only());
        let with_error = service.analyze_incremental(None).expect("Incremental analysis failed.");

        // Should have at least one parse error
        assert!(!with_error.issues.is_empty(), "Parse error should produce at least one issue");

        db.update(FileId::new(b"src/a.php"), Cow::Owned(b"<?php\nfunction valid(): int { return 1; }\n".to_vec()));
        service.update_database(db.read_only());
        let fixed = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&fixed.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "After parse error recovery: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_symbol_added_to_existing_file() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction first(): int { return 1; }\n"),
            ("src/b.php", "<?php\nfunction caller(): int { return first(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(
            FileId::new(b"src/a.php"),
            Cow::Owned(
                b"<?php\nfunction first(): int { return 1; }\nfunction second(): string { return 'two'; }\n".to_vec(),
            ),
        );
        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "After symbol addition: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_symbol_removed_from_existing_file() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction first(): int { return 1; }\nfunction second(): string { return 'two'; }\n"),
            ("src/b.php", "<?php\nfunction caller(): int { return first(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(FileId::new(b"src/a.php"), Cow::Owned(b"<?php\nfunction first(): int { return 1; }\n".to_vec()));
        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "After symbol removal: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_rapid_edit_cycles_stress() {
        let base_a = "<?php\nfunction compute(int $x): int { return $x * 2; }\n";

        let mut db = make_database(vec![
            ("src/a.php", base_a),
            ("src/b.php", "<?php\nfunction use_compute(): int { return compute(5); }\n"),
            ("src/c.php", "<?php\nfunction chain(): int { return compute(use_compute()); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        let edits = [
            "<?php\nfunction compute(int $x): int { return $x * 3; }\n",
            "<?php\nfunction compute(int $x): int { return $x + 1; }\n",
            "<?php\nfunction compute(int $x): string { return (string)$x; }\n",
            base_a,
            "<?php\nfunction compute(int $x): int { return $x * 2; }\nfunction helper(): int { return 0; }\n",
            "<?php\nfunction compute(int $x): int { return $x * 2; }\nfunction helper(): string { return ''; }\n",
            base_a,
            "<?php\nfunction compute(string $x): int { return (int)$x * 2; }\n",
            base_a,
            "<?php\n",
        ];

        for (i, edit) in edits.iter().enumerate() {
            db.update(FileId::new(b"src/a.php"), Cow::Owned(edit.as_bytes().to_vec()));
            service.update_database(db.read_only());
            let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

            let mut fresh_service = make_service(&db);
            let full = fresh_service.analyze().expect("Full analysis failed.");

            let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
            assert!(
                only_incr.is_empty() && only_full.is_empty(),
                "Rapid edit cycle {}: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}",
                i + 1
            );
        }
    }

    #[test]
    fn test_incremental_all_files_changed() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction a(): int { return 1; }\n"),
            ("src/b.php", "<?php\nfunction b(): int { return 2; }\n"),
            ("src/c.php", "<?php\nfunction c(): int { return a() + b(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(FileId::new(b"src/a.php"), Cow::Owned(b"<?php\nfunction a(): string { return 'a'; }\n".to_vec()));
        db.update(FileId::new(b"src/b.php"), Cow::Owned(b"<?php\nfunction b(): string { return 'b'; }\n".to_vec()));
        db.update(
            FileId::new(b"src/c.php"),
            Cow::Owned(b"<?php\nfunction c(): string { return a() . b(); }\n".to_vec()),
        );

        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "All files changed: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_file_replaced_entirely() {
        let mut db = make_database(vec![
            ("src/a.php", "<?php\nfunction old_func(): int { return 1; }\n"),
            ("src/b.php", "<?php\nfunction caller(): int { return old_func(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        db.update(
            FileId::new(b"src/a.php"),
            Cow::Owned(
                b"<?php\nclass NewClass {\n    public function method(): string { return 'hello'; }\n}\n".to_vec(),
            ),
        );

        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "File replaced entirely: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    #[test]
    fn test_incremental_empty_to_nonempty_and_back() {
        let mut db = make_database(vec![("src/a.php", "<?php\n"), ("src/b.php", "<?php\nfunction user(): void {}\n")]);

        let mut service = make_service(&db);
        let initial = service.analyze().expect("Full analysis failed.");

        db.update(FileId::new(b"src/a.php"), Cow::Owned(b"<?php\nfunction new_thing(): int { return 42; }\n".to_vec()));
        service.update_database(db.read_only());
        let with_content = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full_with = fresh_service.analyze().expect("Full analysis failed.");
        let (only_incr, only_full) = diff_issues(&with_content.issues, &full_with.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Empty to nonempty: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );

        db.update(FileId::new(b"src/a.php"), Cow::Owned(b"<?php\n".to_vec()));
        service.update_database(db.read_only());
        let back_to_empty = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service2 = make_service(&db);
        let full_empty = fresh_service2.analyze().expect("Full analysis failed.");
        let (only_incr, only_full) = diff_issues(&back_to_empty.issues, &full_empty.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Back to empty: incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );

        assert_eq!(
            initial.issues.len(),
            back_to_empty.issues.len(),
            "After reverting to empty, issue count should match initial"
        );
    }

    #[test]
    fn test_memory_stability_body_only_edits() {
        let original =
            "<?php\nclass Greeter {\n    public function greet(string $name): string { return 'Hello ' . $name; }\n}\n";

        let mut db = make_database(vec![
            ("src/greeter.php", original),
            ("src/main.php", "<?php\nfunction main(): void { echo (new Greeter())->greet('world'); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        let baseline_refs = service.symbol_references().total_map_entries();
        let baseline_files = service.tracked_file_count();

        for i in 0..50 {
            let edited = format!(
                "<?php\nclass Greeter {{\n    public function greet(string $name): string {{ return 'Hi #{} ' . $name; }}\n}}\n",
                i
            );
            db.update(FileId::new(b"src/greeter.php"), Cow::Owned(edited.into_bytes()));
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental analysis failed.");

            db.update(FileId::new(b"src/greeter.php"), Cow::Owned(original.as_bytes().to_vec()));
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental analysis failed.");
        }

        let final_refs = service.symbol_references().total_map_entries();
        let final_files = service.tracked_file_count();

        assert_eq!(
            baseline_files, final_files,
            "File count should remain stable: baseline={}, final={}",
            baseline_files, final_files
        );

        let diff = (final_refs as i64 - baseline_refs as i64).unsigned_abs();
        assert!(
            diff <= 5,
            "Reference entries should remain stable across body-only edit cycles.\n  Baseline: {}\n  After 100 cycles: {}\n  Growth: {}",
            baseline_refs,
            final_refs,
            diff
        );
    }

    #[test]
    fn test_memory_stability_signature_edits() {
        let original = "<?php\nfunction compute(): int { return 42; }\n";

        let mut db = make_database(vec![
            ("src/compute.php", original),
            ("src/caller.php", "<?php\nfunction caller(): int { return compute(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        let baseline_refs = service.symbol_references().total_map_entries();

        for i in 0..30 {
            let edited = format!("<?php\nfunction compute(): string {{ return 'value_{}'; }}\n", i);
            db.update(FileId::new(b"src/compute.php"), Cow::Owned(edited.into_bytes()));
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental analysis failed.");

            db.update(FileId::new(b"src/compute.php"), Cow::Owned(original.as_bytes().to_vec()));
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental analysis failed.");
        }

        let final_refs = service.symbol_references().total_map_entries();
        let diff = (final_refs as i64 - baseline_refs as i64).unsigned_abs();

        assert!(
            diff <= 5,
            "Reference entries should remain stable across signature edit cycles.\n  Baseline: {}\n  After 60 cycles: {}\n  Growth: {}",
            baseline_refs,
            final_refs,
            diff
        );
    }

    #[test]
    fn test_memory_stability_mixed_edits() {
        let base = "<?php\nfunction alpha(): int { return 1; }\n";

        let mut db = make_database(vec![
            ("src/a.php", base),
            ("src/b.php", "<?php\nfunction beta(): int { return alpha(); }\n"),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        let baseline_refs = service.symbol_references().total_map_entries();
        let baseline_files = service.tracked_file_count();

        for i in 0..20 {
            let body_edit = format!("<?php\nfunction alpha(): int {{ return {}; }}\n", i);
            db.update(FileId::new(b"src/a.php"), Cow::Owned(body_edit.into_bytes()));
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental analysis failed.");

            db.update(
                FileId::new(b"src/a.php"),
                Cow::Owned(b"<?php\nfunction alpha(): string { return 'x'; }\n".to_vec()),
            );
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental analysis failed.");

            db.update(
                FileId::new(b"src/a.php"),
                Cow::Owned(b"<?php\nfunction alpha(): string { return 'x'; }\nfunction extra(): void {}\n".to_vec()),
            );
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental analysis failed.");

            db.update(FileId::new(b"src/a.php"), Cow::Owned(base.as_bytes().to_vec()));
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental analysis failed.");
        }

        let final_refs = service.symbol_references().total_map_entries();
        let final_files = service.tracked_file_count();

        assert_eq!(baseline_files, final_files, "File count drift");
        let diff = (final_refs as i64 - baseline_refs as i64).unsigned_abs();
        assert!(
            diff <= 5,
            "Reference entries should remain stable across mixed edit cycles.\n  Baseline: {}\n  After 80 cycles: {}\n  Growth: {}",
            baseline_refs,
            final_refs,
            diff
        );
    }

    /// Regression test for https://github.com/carthage-software/mago/issues/1178
    ///
    /// Editing an unrelated file (body-only change) must not lose codebase-level
    /// issues from other files (e.g. incompatible return types from class hierarchy).
    #[test]
    fn test_incremental_body_only_unrelated_file_preserves_codebase_issues() {
        let base =
            concat!("<?php\n", "class Base {\n", "    public function process(): string { return 'hello'; }\n", "}\n",);
        let child = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "}\n",
        );
        let unrelated = concat!(
            "<?php\n",
            "class Unrelated {\n",
            "    public function greet(): string { return 'hello'; }\n",
            "}\n",
        );

        let mut db =
            make_database(vec![("src/Base.php", base), ("src/Child.php", child), ("src/Unrelated.php", unrelated)]);

        let mut service = make_service(&db);
        let initial = service.analyze().expect("Full analysis failed.");

        // Sanity: initial analysis should have at least one issue (incompatible return type).
        let mut fresh_service = make_service(&db);
        let full_initial = fresh_service.analyze().expect("Full analysis failed.");
        assert_eq!(initial.issues.len(), full_initial.issues.len());

        // Body-only change to an unrelated file.
        let unrelated_v2 =
            concat!("<?php\n", "class Unrelated {\n", "    public function greet(): string { return 'hi'; }\n", "}\n",);
        db.update(FileId::new(b"src/Unrelated.php"), Cow::Owned(unrelated_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service2 = make_service(&db);
        let full = fresh_service2.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Body-only change to unrelated file lost codebase issues.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    /// Regression test for https://github.com/carthage-software/mago/issues/1176
    ///
    /// Editing a file with codebase-level issues (body-only change) must preserve
    /// those codebase-level issues and not lose them after re-population.
    #[test]
    fn test_incremental_body_only_same_file_preserves_codebase_issues() {
        let base = concat!(
            "<?php\n",
            "class Base {\n",
            "    public function process(int $id): string { return 'hello'; }\n",
            "}\n",
        );
        let child = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(int $id): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child)]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        // Body-only change to Child.php (modify method body, keep signature).
        let child_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(int $id): float { return 2.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Body-only change to file with codebase issues lost them.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    /// Regression test: signature change in one file must preserve codebase-level
    /// issues in other files that are not affected by the change.
    #[test]
    fn test_incremental_signature_change_preserves_unaffected_codebase_issues() {
        let base =
            concat!("<?php\n", "class Base {\n", "    public function process(): string { return 'hello'; }\n", "}\n",);
        let child = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "}\n",
        );
        // Independent class in a separate file - signature change here should
        // not affect the codebase issues for Base/Child hierarchy.
        let other =
            concat!("<?php\n", "class Other {\n", "    public function compute(): int { return 42; }\n", "}\n",);
        let user = concat!(
            "<?php\n",
            "class OtherUser {\n",
            "    public function run(): int { return (new Other())->compute(); }\n",
            "}\n",
        );

        let mut db = make_database(vec![
            ("src/Base.php", base),
            ("src/Child.php", child),
            ("src/Other.php", other),
            ("src/OtherUser.php", user),
        ]);

        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        // Signature change to Other.php (unrelated to Base/Child hierarchy).
        let other_v2 = concat!(
            "<?php\n",
            "class Other {\n",
            "    public function compute(): string { return 'hello'; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Other.php"), Cow::Owned(other_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Signature change in unrelated file lost codebase issues.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    /// Regression test: body-only change in a child class must re-populate its metadata
    /// so the analyzer can still detect incompatible return types, undefined method calls, etc.
    #[test]
    fn test_incremental_body_only_change_in_child_class_preserves_analysis() {
        let base =
            concat!("<?php\n", "class Base {\n", "    public function process(): string { return 'base'; }\n", "}\n",);
        let child_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_service(&db);
        let initial = service.analyze().expect("Full analysis failed.");

        // Body-only change: add a statement inside the method body.
        let child_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { echo 'hi'; return 1.0; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Body-only change in child class lost analysis issues.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );

        // Ensure we didn't lose issues compared to initial analysis
        // (the incompatible-return-type should still be present).
        assert!(
            incremental.issues.len() >= initial.issues.len(),
            "Body-only change reduced issue count from {} to {}",
            initial.issues.len(),
            incremental.issues.len()
        );
    }

    /// Regression test: signature change (adding #[Override]) must not lose unrelated
    /// per-file analyzer issues like unused-method.
    #[test]
    fn test_incremental_signature_change_override_preserves_unused_method() {
        let base =
            concat!("<?php\n", "class Base {\n", "    public function process(): string { return 'base'; }\n", "}\n",);
        let child_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_service(&db);
        service.analyze().expect("Initial analysis failed.");

        // Signature change: add #[Override] attribute.
        let child_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    #[\\Override] public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let incremental = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh_service = make_service(&db);
        let full = fresh_service.analyze().expect("Full analysis failed.");

        let (only_incr, only_full) = diff_issues(&incremental.issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "Signature change (add Override) lost issues.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
    }

    fn make_service_with_settings(db: &Database<'_>, settings: Settings) -> IncrementalAnalysisService {
        IncrementalAnalysisService::new(
            db.read_only(),
            CodebaseMetadata::new(),
            SymbolReferences::new(),
            settings,
            ParserSettings::default(),
            Arc::clone(&PLUGIN_REGISTRY),
        )
    }

    /// Regression test: body-only change followed by signature change must not lose issues.
    /// This reproduces the exact user scenario: first add `$this->something()` (body-only),
    /// then add `#[Override]` (signature change).
    #[test]
    fn test_incremental_body_then_signature_change_preserves_all_issues() {
        let settings =
            Settings { check_missing_override: true, find_unused_parameters: true, diff: true, ..Default::default() };

        let base = concat!(
            "<?php\n",
            "class Base {\n",
            "    public function process(int $id): string { return 'base'; }\n",
            "}\n",
        );
        let child_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(int $id): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_service_with_settings(&db, settings.clone());
        service.analyze().expect("Initial analysis failed.");

        // Cycle 1: body-only change - add $this->something() call.
        let child_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(int $id): float { $this->something(); return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let cycle1 = service.analyze_incremental(None).expect("Incremental analysis failed.");

        let mut fresh1 = make_service_with_settings(&db, settings.clone());
        let full1 = fresh1.analyze().expect("Full analysis failed.");
        let (only_incr1, only_full1) = diff_issues(&cycle1.issues, &full1.issues);
        assert!(
            only_incr1.is_empty() && only_full1.is_empty(),
            "Cycle 1 (body-only) mismatch.\n  Only in incremental: {only_incr1:?}\n  Only in full: {only_full1:?}"
        );

        // Cycle 2: signature change - add #[Override] attribute.
        let child_v3 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    #[\\Override] public function process(int $id): float { $this->something(); return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v3.as_bytes().to_vec()));
        service.update_database(db.read_only());
        let child_id = FileId::new(b"src/Child.php");
        let cycle2 = service
            .analyze_incremental(Some(&[child_id]))
            .expect("Incremental analysis failed after signature change following body-only change.");

        let mut fresh2 = make_service_with_settings(&db, settings);
        let full2 = fresh2.analyze().expect("Full analysis failed.");

        let (only_incr2, only_full2) = diff_issues(&cycle2.issues, &full2.issues);
        assert!(
            only_incr2.is_empty() && only_full2.is_empty(),
            "Cycle 2 (signature change after body-only) mismatch.\n  Only in incremental: {only_incr2:?}\n  Only in full: {only_full2:?}"
        );
    }

    fn make_watch_service(db: &Database<'_>) -> IncrementalAnalysisService {
        let mut service = make_service_with_settings(
            db,
            Settings {
                diff: true,
                find_unused_definitions: true,
                find_unused_parameters: true,
                check_missing_override: true,
                ..Default::default()
            },
        );
        service.set_editor_artifacts(true);
        service
    }

    /// Compare incremental analysis against a fresh full analysis.
    /// Panics with a detailed diff if they disagree.
    fn assert_matches_full(service: &IncrementalAnalysisService, db: &Database<'_>, context: &str) {
        let incremental_issues = service.collect_all_issues();
        let mut fresh = make_watch_service(db);
        let full = fresh.analyze().expect("Full analysis failed.");
        let (only_incr, only_full) = diff_issues(&incremental_issues, &full.issues);
        assert!(
            only_incr.is_empty() && only_full.is_empty(),
            "[{context}] incremental != full.\n  Only in incremental: {only_incr:?}\n  Only in full: {only_full:?}"
        );
        let notes = |issues: &IssueCollection| {
            let mut notes: Vec<_> = issues
                .iter()
                .flat_map(|issue| issue.annotations.iter().map(|note| (&issue.code, &issue.message, note.span)))
                .map(|note| format!("{note:?}"))
                .collect();
            notes.sort_unstable();
            notes
        };
        assert_eq!(notes(&incremental_issues), notes(&full.issues), "[{context}] notes");
        for file in db.files().filter(|_| service.editor_artifacts) {
            let rows = |service: &IncrementalAnalysisService| {
                service.editor_file(file.id).map(|data| (data.methods.clone(), data.members.clone()))
            };
            assert_eq!(rows(service), rows(&fresh), "[{context}] {}", mago_bytes::BytesDisplay(&file.name));
        }
    }

    #[test]
    fn incremental_updates_release_skip_sets_before_the_next_pass() {
        let mut database = make_database(vec![
            ("changed.php", "<?php class Changed { public function run(): int { return 1; } }"),
            ("stable.php", "<?php class Stable { public function run(): int { return 1; } }"),
            ("consumer.php", "<?php function consume(Changed $value): int { return $value->run(); }"),
        ]);
        let file = FileId::new(b"changed.php");
        let mut service = make_watch_service(&database);
        service.analyze().unwrap();

        for contents in [
            "<?php class Changed { public function run(): int { return 2; } }",
            "<?php class Changed { public function run(): string { return 'changed'; } }",
            "<?php class Changed { public function run(): string { return 'again'; } }",
        ] {
            database.update(file, Cow::Borrowed(contents.as_bytes()));
            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[file])).unwrap();
            assert_eq!(service.codebase.safe_symbols.capacity(), 0);
            assert_eq!(service.codebase.safe_symbol_members.capacity(), 0);
            assert_matches_full(&service, &database, contents);
        }

        service.analyze_incremental(Some(&[])).unwrap();
        assert_eq!(service.codebase.safe_symbols.capacity(), 0);
        assert_eq!(service.codebase.safe_symbol_members.capacity(), 0);
        assert_matches_full(&service, &database, "unchanged after releasing skip sets");
    }

    #[test]
    fn test_watch_class_alias_target_changes() {
        let real = concat!(
            "<?php\n",
            "class First { public function value(): int { return 1; } }\n",
            "class Second { public function value(): string { return ''; } }\n",
        );
        let alias = "<?php\nclass_alias(First::class, Alias::class);\n";
        let consumer = concat!(
            "<?php\n",
            "function consume(Alias $value): int { return $value->value(); }\n",
            "consume(new First());\n",
        );

        let mut db =
            make_database(vec![("src/Real.php", real), ("src/Alias.php", alias), ("src/Consumer.php", consumer)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial class alias");

        db.update(
            FileId::new(b"src/Alias.php"),
            Cow::Owned(b"<?php\nclass_alias(Second::class, Alias::class);\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "changed class alias target");

        db.update(FileId::new(b"src/Alias.php"), Cow::Owned(b"<?php\n".to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "removed class alias");
    }

    #[test]
    fn unchanged_alias_declarations_follow_binding_changes() {
        use mago_codex::reference::ReferenceOrigin;
        use mago_word::word;

        let target = "<?php class First { public function value(): int { return 1; } }";
        let mut database = make_database(vec![
            ("src/Target.php", target),
            ("src/Alias.php", "<?php class_alias(First::class, Alias::class);"),
            (
                "src/Consumer.php",
                "<?php function consume(): int { return (new Alias())->value(); } (new Alias())->value();",
            ),
            ("src/Stable.php", "<?php function stable(): void { missing_stable(); }"),
        ]);

        let target_id = FileId::new(b"src/Target.php");
        let stable_id = FileId::new(b"src/Stable.php");
        let mut service = make_watch_service(&database);
        service.analyze().unwrap();
        assert_matches_full(&service, &database, "initial alias binding");
        let caller_references = |references: &SymbolReferences| {
            let mut result = Vec::new();
            references.for_each_reference(|origin, target, kind| {
                if match origin {
                    ReferenceOrigin::Symbol((name, _)) => name == word("consume"),
                    ReferenceOrigin::File(name) => name == word("src/Consumer.php"),
                } {
                    result.push((origin, target, kind));
                }
            });

            result.sort_unstable();
            result
        };

        for source in [
            "<?php",
            target,
            "<?php class First { public function value(): int { return 1; } }
                class Alias { public function value(): string { return 'shadow'; } }",
            target,
        ] {
            database.update(target_id, Cow::Borrowed(source.as_bytes()));
            service.update_database(database.read_only());
            service.analyze_incremental(Some(&[target_id])).unwrap();
            let mut fresh = make_watch_service(&database);
            let full = fresh.analyze().unwrap();
            let (only_incremental, only_full) = diff_issues(&service.collect_all_issues(), &full.issues);
            assert!(
                only_incremental.is_empty() && only_full.is_empty(),
                "{source}: incremental {only_incremental:?}; full {only_full:?}",
            );
            assert_eq!(
                caller_references(&service.native_symbol_references),
                caller_references(&fresh.native_symbol_references),
                "{source}",
            );
        }

        let unchanged = Arc::clone(&service.file_states[&stable_id].unreconciled_analysis_issues);
        database.update(
            target_id,
            Cow::Borrowed(b"<?php class First { public function value(): string { return 'changed'; } }"),
        );

        service.update_database(database.read_only());
        service.analyze_incremental(Some(&[target_id])).unwrap();
        assert!(Arc::ptr_eq(&unchanged, &service.file_states[&stable_id].unreconciled_analysis_issues));
        assert_matches_full(&service, &database, "same alias binding after target signature changes");
    }

    /// Parent changes return type making child's override incompatible.
    #[test]
    fn test_watch_parent_return_type_change_child_untouched() {
        let base_v1 = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base_v1), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Parent changes return type to int — child's override is now incompatible.
        let base_v2 = "<?php\nclass Base {\n    public function run(): int { return 42; }\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent return type changed");

        // Revert parent — child should be compatible again.
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent reverted");
    }

    /// Parent changes parameter type making child's override incompatible.
    #[test]
    fn test_watch_parent_param_type_change_child_untouched() {
        let base_v1 = "<?php\nclass Base {\n    public function process(int $x): void { echo $x; }\n}\n";
        let child =
            "<?php\nclass Child extends Base {\n    public function process(int $x): void { echo $x + 1; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base_v1), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Parent changes parameter type to string.
        let base_v2 = "<?php\nclass Base {\n    public function process(string $x): void { echo $x; }\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent param type changed");
    }

    /// Parent adds a new method — child's existing override should still work.
    #[test]
    fn test_watch_parent_adds_method_child_untouched() {
        let base_v1 = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base_v1), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Parent adds a new method.
        let base_v2 = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n    public function extra(): void {}\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent added method");
    }

    /// Parent removes the method that child overrides.
    #[test]
    fn test_watch_parent_removes_overridden_method() {
        let base_v1 = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n    public function other(): void {}\n}\n";
        let child = "<?php\nclass Child extends Base {\n    #[\\Override] public function run(): string { return 'child'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base_v1), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Parent removes the overridden method — child's #[Override] now has no parent method.
        let base_v2 = "<?php\nclass Base {\n    public function other(): void {}\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent removed overridden method");
    }

    /// Child changes return type to become incompatible with parent.
    #[test]
    fn test_watch_child_return_type_becomes_incompatible() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child_v1 = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - compatible");

        // Child changes return type to float — now incompatible.
        let child_v2 = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n}\n";
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child return type incompatible");

        // Child fixes return type — compatible again.
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child return type fixed");
    }

    /// Child adds #[Override] attribute — signature change.
    #[test]
    fn test_watch_child_adds_override_attribute() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child_v1 = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n    private function unused(): void {}\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - no Override");

        // Add #[Override].
        let child_v2 = "<?php\nclass Child extends Base {\n    #[\\Override] public function run(): string { return 'child'; }\n    private function unused(): void {}\n}\n";
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child added Override");
    }

    /// Child removes #[Override] attribute — signature change, should report missing-override.
    #[test]
    fn test_watch_child_removes_override_attribute() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child_v1 = "<?php\nclass Child extends Base {\n    #[\\Override] public function run(): string { return 'child'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - with Override");

        // Remove #[Override].
        let child_v2 = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n}\n";
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child removed Override");
    }

    /// Body-only change in child class with diff=true.
    #[test]
    fn test_watch_body_change_in_child() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child_v1 = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n    private function unused(): void {}\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Body-only change in child.
        let child_v2 = "<?php\nclass Child extends Base {\n    public function run(): float { echo 'hi'; return 1.0; }\n    private function unused(): void {}\n}\n";
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "body change in child");
    }

    /// Body-only change in parent class with diff=true.
    #[test]
    fn test_watch_body_change_in_parent() {
        let base_v1 = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n    private function unused(): void {}\n}\n";

        let mut db = make_database(vec![("src/Base.php", base_v1), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Body-only change in parent.
        let base_v2 = "<?php\nclass Base {\n    public function run(): string { return 'changed'; }\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "body change in parent");
    }

    /// Body-only change in unrelated file with diff=true.
    #[test]
    fn test_watch_body_change_in_unrelated_file() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n    private function unused(): void {}\n}\n";
        let unrelated_v1 = "<?php\nclass Unrelated {\n    public function greet(): string { return 'hello'; }\n}\n";

        let mut db =
            make_database(vec![("src/Base.php", base), ("src/Child.php", child), ("src/Unrelated.php", unrelated_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Body-only change in unrelated file.
        let unrelated_v2 = "<?php\nclass Unrelated {\n    public function greet(): string { return 'hi'; }\n}\n";
        db.update(FileId::new(b"src/Unrelated.php"), Cow::Owned(unrelated_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "body change in unrelated file");
    }

    /// Add a method to one class in a multi-class file — other class's issues preserved.
    #[test]
    fn test_watch_add_method_multi_class_file() {
        let base = "<?php\nclass Base {\n    public function process(): string { return 'ok'; }\n}\n";
        let child_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
            "\n",
            "class Helper {\n",
            "    public function help(): void { echo 'help'; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Add a method to Helper — signature change for Helper, Child untouched.
        let child_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
            "\n",
            "class Helper {\n",
            "    public function help(): void { echo 'help'; }\n",
            "    public function extra(): void { echo []; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "added method to Helper");

        // Revert — should restore original issues exactly.
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "reverted Helper method addition");
    }

    /// Remove a method from a class.
    #[test]
    fn test_watch_remove_method_from_class() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function run(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "    private function alsoUnused(): void {}\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Remove alsoUnused method.
        let child_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function run(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "removed method");
    }

    /// Add a new private unused method.
    #[test]
    fn test_watch_add_unused_private_method() {
        let code_v1 = "<?php\nclass Foo {\n    public function bar(): void { echo 'bar'; }\n}\n";

        let mut db = make_database(vec![("src/Foo.php", code_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Add an unused private method.
        let code_v2 = "<?php\nclass Foo {\n    public function bar(): void { echo 'bar'; }\n    private function secret(): void {}\n}\n";
        db.update(FileId::new(b"src/Foo.php"), Cow::Owned(code_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "added unused private method");
    }

    /// A private method was called; caller is removed → method becomes unused.
    #[test]
    fn test_watch_method_becomes_unused_after_caller_removed() {
        let code_v1 = concat!(
            "<?php\n",
            "class Foo {\n",
            "    public function bar(): void { $this->helper(); }\n",
            "    private function helper(): void { echo 'help'; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Foo.php", code_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - helper is used");

        // Remove the call to helper — it becomes unused.
        let code_v2 = concat!(
            "<?php\n",
            "class Foo {\n",
            "    public function bar(): void { echo 'no helper'; }\n",
            "    private function helper(): void { echo 'help'; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Foo.php"), Cow::Owned(code_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "helper became unused");
    }

    /// A private method was unused; caller is added → method is now used.
    #[test]
    fn test_watch_method_becomes_used_after_caller_added() {
        let code_v1 = concat!(
            "<?php\n",
            "class Foo {\n",
            "    public function bar(): void { echo 'no helper'; }\n",
            "    private function helper(): void { echo 'help'; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Foo.php", code_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - helper is unused");

        // Add a call to helper — it becomes used.
        let code_v2 = concat!(
            "<?php\n",
            "class Foo {\n",
            "    public function bar(): void { $this->helper(); }\n",
            "    private function helper(): void { echo 'help'; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Foo.php"), Cow::Owned(code_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "helper became used");
    }

    /// Cross-file reference: function called from another file, that file removes the call.
    #[test]
    fn test_watch_cross_file_reference_removed() {
        let lib = "<?php\nfunction helper(): int { return 42; }\n";
        let caller_v1 = "<?php\nfunction main_fn(): int { return helper(); }\n";

        let mut db = make_database(vec![("src/lib.php", lib), ("src/caller.php", caller_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Caller stops calling helper.
        let caller_v2 = "<?php\nfunction main_fn(): int { return 99; }\n";
        db.update(FileId::new(b"src/caller.php"), Cow::Owned(caller_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "cross-file reference removed");
    }

    /// Cross-file reference: function was not called, another file adds a call.
    #[test]
    fn test_watch_cross_file_reference_added() {
        let lib = "<?php\nfunction helper(): int { return 42; }\n";
        let caller_v1 = "<?php\nfunction main_fn(): int { return 99; }\n";

        let mut db = make_database(vec![("src/lib.php", lib), ("src/caller.php", caller_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - no call");

        // Caller adds a call to helper.
        let caller_v2 = "<?php\nfunction main_fn(): int { return helper(); }\n";
        db.update(FileId::new(b"src/caller.php"), Cow::Owned(caller_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "cross-file reference added");
    }

    /// Parent class deleted — child's extends is now dangling.
    #[test]
    fn test_watch_parent_class_deleted() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n    private function unused(): void {}\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Delete parent class file.
        db.delete(FileId::new(b"src/Base.php"));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent deleted");
    }

    /// Child class deleted — parent should be unaffected.
    #[test]
    fn test_watch_child_class_deleted() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n    private function unused(): void {}\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Delete child class file.
        db.delete(FileId::new(b"src/Child.php"));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child deleted");
    }

    /// Parent class re-added after deletion.
    #[test]
    fn test_watch_parent_class_deleted_then_readded() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Delete parent.
        db.delete(FileId::new(b"src/Base.php"));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent deleted");

        // Re-add parent.
        db.add(File::new(
            Cow::Owned(b"src/Base.php".to_vec()),
            FileType::Host,
            None,
            Cow::Owned(base.as_bytes().to_vec()),
        ));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent re-added");
    }

    /// File has two classes; change signature of one, other's issues preserved.
    #[test]
    fn test_watch_multi_class_file_one_class_signature_change() {
        let base = "<?php\nclass Base {\n    public function process(): string { return 'ok'; }\n}\n";
        let file_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
            "\n",
            "class AnotherClass {\n",
            "    public function doStuff(): void { echo 'stuff'; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Classes.php", file_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change AnotherClass signature — Child issues must be preserved.
        let file_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
            "\n",
            "class AnotherClass {\n",
            "    public function doStuff(): void { echo 'stuff'; }\n",
            "    public function newMethod(): void { echo []; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Classes.php"), Cow::Owned(file_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "one class changed in multi-class file");
    }

    /// File has two classes; change signature of one, then revert.
    #[test]
    fn test_watch_multi_class_file_change_and_revert() {
        let base = "<?php\nclass Base {\n    public function process(): string { return 'ok'; }\n}\n";
        let file_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
            "\n",
            "class Helper {\n",
            "    public function help(): void { echo 'help'; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Classes.php", file_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change Helper.
        let file_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
            "\n",
            "class Helper {\n",
            "    public function help(): void { echo 'help'; }\n",
            "    public function extra(): int { return 1; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Classes.php"), Cow::Owned(file_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "changed Helper");

        // Revert.
        db.update(FileId::new(b"src/Classes.php"), Cow::Owned(file_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "reverted multi-class file");
    }

    /// File has two classes; body-only change in one, other's issues preserved.
    #[test]
    fn test_watch_multi_class_file_body_only_change() {
        let base = "<?php\nclass Base {\n    public function process(): string { return 'ok'; }\n}\n";
        let file_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "}\n",
            "\n",
            "class Helper {\n",
            "    public function help(): void { echo 'help'; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Classes.php", file_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Body-only change in Helper.
        let file_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "}\n",
            "\n",
            "class Helper {\n",
            "    public function help(): void { echo 'changed'; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Classes.php"), Cow::Owned(file_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "body-only change in multi-class file");
    }

    /// A new child class is added in a new file extending an existing parent.
    #[test]
    fn test_watch_new_child_class_added() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - no child");

        // Add a new child class file with incompatible return type.
        let child = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n}\n";
        db.add(File::new(
            Cow::Owned(b"src/Child.php".to_vec()),
            FileType::Host,
            None,
            Cow::Owned(child.as_bytes().to_vec()),
        ));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "new child class added");
    }

    /// An interface is implemented; then the implementation is removed.
    #[test]
    fn test_watch_interface_implementation_added_and_removed() {
        let iface = "<?php\ninterface Printable {\n    public function print(): string;\n}\n";
        let class_v1 = "<?php\nclass Printer {\n    public function print(): string { return 'hello'; }\n}\n";

        let mut db = make_database(vec![("src/Printable.php", iface), ("src/Printer.php", class_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - no implementation");

        // Add implements clause.
        let class_v2 =
            "<?php\nclass Printer implements Printable {\n    public function print(): string { return 'hello'; }\n}\n";
        db.update(FileId::new(b"src/Printer.php"), Cow::Owned(class_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "added implements");

        // Remove implements clause.
        db.update(FileId::new(b"src/Printer.php"), Cow::Owned(class_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "removed implements");
    }

    /// Multiple sequential signature changes across different files.
    #[test]
    fn test_watch_sequential_changes_across_files() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n    private function unused(): void {}\n}\n";
        let user_code = "<?php\nfunction useChild(): string { return (new Child())->run(); }\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child), ("src/user.php", user_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Cycle 1: Change base return type.
        db.update(
            FileId::new(b"src/Base.php"),
            Cow::Owned(b"<?php\nclass Base {\n    public function run(): int { return 42; }\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "cycle 1: base changed");

        // Cycle 2: Change child return type to match new base.
        db.update(
            FileId::new(b"src/Child.php"),
            Cow::Owned(b"<?php\nclass Child extends Base {\n    public function run(): int { return 99; }\n    private function unused(): void {}\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "cycle 2: child matched base");

        // Cycle 3: Change user code.
        db.update(
            FileId::new(b"src/user.php"),
            Cow::Owned(b"<?php\nfunction useChild(): int { return (new Child())->run() + 1; }\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "cycle 3: user code changed");
    }

    /// Alternating body and signature changes in the same file.
    #[test]
    fn test_watch_alternating_body_and_signature_changes() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child_v1 = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n    private function unused(): void {}\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Body change.
        let child_body = "<?php\nclass Child extends Base {\n    public function run(): float { echo 'x'; return 1.0; }\n    private function unused(): void {}\n}\n";
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_body.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "body change");

        // Signature change.
        let child_sig = "<?php\nclass Child extends Base {\n    #[\\Override] public function run(): float { echo 'x'; return 1.0; }\n    private function unused(): void {}\n}\n";
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_sig.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "signature change");

        // Another body change.
        let child_body2 = "<?php\nclass Child extends Base {\n    #[\\Override] public function run(): float { echo 'y'; return 2.0; }\n    private function unused(): void {}\n}\n";
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_body2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "another body change");

        // Revert to original.
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "reverted to original");
    }

    /// Three-level inheritance chain: grandparent, parent, child.
    #[test]
    fn test_watch_three_level_inheritance() {
        let grandparent = "<?php\nclass GrandParent_ {\n    public function run(): string { return 'gp'; }\n}\n";
        let parent =
            "<?php\nclass Parent_ extends GrandParent_ {\n    public function run(): string { return 'parent'; }\n}\n";
        let child = "<?php\nclass Child extends Parent_ {\n    public function run(): string { return 'child'; }\n}\n";

        let mut db = make_database(vec![
            ("src/GrandParent.php", grandparent),
            ("src/Parent.php", parent),
            ("src/Child.php", child),
        ]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change grandparent return type — should cascade to parent and child.
        db.update(
            FileId::new(b"src/GrandParent.php"),
            Cow::Owned(b"<?php\nclass GrandParent_ {\n    public function run(): int { return 42; }\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "grandparent changed");

        // Fix parent to match.
        db.update(
            FileId::new(b"src/Parent.php"),
            Cow::Owned(
                b"<?php\nclass Parent_ extends GrandParent_ {\n    public function run(): int { return 1; }\n}\n"
                    .to_vec(),
            ),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent fixed");

        // Fix child to match.
        db.update(
            FileId::new(b"src/Child.php"),
            Cow::Owned(
                b"<?php\nclass Child extends Parent_ {\n    public function run(): int { return 2; }\n}\n".to_vec(),
            ),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child fixed");
    }

    /// Delete and re-add a file with different content.
    #[test]
    fn test_watch_delete_and_readd_different_content() {
        let a = "<?php\nfunction helper(): int { return 42; }\n";
        let b = "<?php\nfunction caller(): int { return helper(); }\n";

        let mut db = make_database(vec![("src/a.php", a), ("src/b.php", b)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Delete a.php.
        db.delete(FileId::new(b"src/a.php"));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "a.php deleted");

        // Re-add a.php with different content.
        db.add(File::new(
            Cow::Owned(b"src/a.php".to_vec()),
            FileType::Host,
            None,
            Cow::Owned(b"<?php\nfunction helper(): string { return 'oops'; }\n".to_vec()),
        ));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "a.php re-added with different content");
    }

    /// File with only a class (no standalone functions) — body change.
    #[test]
    fn test_watch_class_only_file_body_change() {
        let code_v1 = concat!(
            "<?php\n",
            "class Service {\n",
            "    public function handle(): void { echo 'v1'; }\n",
            "    private function log(): void { echo 'log'; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Service.php", code_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Body change that doesn't affect signature.
        let code_v2 = concat!(
            "<?php\n",
            "class Service {\n",
            "    public function handle(): void { echo 'v2'; $this->log(); }\n",
            "    private function log(): void { echo 'log'; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Service.php"), Cow::Owned(code_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "body change — log now used");

        // Remove the call again — log becomes unused.
        db.update(FileId::new(b"src/Service.php"), Cow::Owned(code_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "reverted — log unused again");
    }

    /// Multiple inheritance hierarchies in different files; change in one hierarchy
    /// must not affect the other.
    #[test]
    fn test_watch_independent_hierarchies() {
        let animal_base = "<?php\nclass Animal {\n    public function speak(): string { return 'generic'; }\n}\n";
        let dog = "<?php\nclass Dog extends Animal {\n    public function speak(): string { return 'woof'; }\n}\n";
        let vehicle_base = "<?php\nclass Vehicle {\n    public function speed(): int { return 0; }\n}\n";
        let car = "<?php\nclass Car extends Vehicle {\n    public function speed(): float { return 60.0; }\n}\n";

        let mut db = make_database(vec![
            ("src/Animal.php", animal_base),
            ("src/Dog.php", dog),
            ("src/Vehicle.php", vehicle_base),
            ("src/Car.php", car),
        ]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change Animal hierarchy — Vehicle hierarchy must be unaffected.
        db.update(
            FileId::new(b"src/Animal.php"),
            Cow::Owned(b"<?php\nclass Animal {\n    public function speak(): int { return 42; }\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "animal hierarchy changed");

        // Change Vehicle hierarchy — Animal hierarchy must be unaffected.
        db.update(
            FileId::new(b"src/Vehicle.php"),
            Cow::Owned(b"<?php\nclass Vehicle {\n    public function speed(): string { return 'fast'; }\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "vehicle hierarchy changed");
    }

    /// Rapid edits to a file with multiple classes — stress test.
    #[test]
    fn test_watch_rapid_edits_multi_class_stress() {
        let base = "<?php\nclass Base {\n    public function process(): string { return 'ok'; }\n}\n";
        let file_original = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function process(): float { return 1.0; }\n",
            "    private function unused(): void {}\n",
            "}\n",
            "\n",
            "class Helper {\n",
            "    public function help(): void { echo 'help'; }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/Classes.php", file_original)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        let edits = [
            // Body change in Helper.
            concat!(
                "<?php\n",
                "class Child extends Base {\n",
                "    public function process(): float { return 1.0; }\n",
                "    private function unused(): void {}\n",
                "}\n",
                "\n",
                "class Helper {\n",
                "    public function help(): void { echo 'changed'; }\n",
                "}\n",
            ),
            // Signature change in Helper (add method).
            concat!(
                "<?php\n",
                "class Child extends Base {\n",
                "    public function process(): float { return 1.0; }\n",
                "    private function unused(): void {}\n",
                "}\n",
                "\n",
                "class Helper {\n",
                "    public function help(): void { echo 'changed'; }\n",
                "    public function extra(): int { return 1; }\n",
                "}\n",
            ),
            // Signature change in Child (add Override).
            concat!(
                "<?php\n",
                "class Child extends Base {\n",
                "    #[\\Override] public function process(): float { return 1.0; }\n",
                "    private function unused(): void {}\n",
                "}\n",
                "\n",
                "class Helper {\n",
                "    public function help(): void { echo 'changed'; }\n",
                "    public function extra(): int { return 1; }\n",
                "}\n",
            ),
            // Remove unused method from Child.
            concat!(
                "<?php\n",
                "class Child extends Base {\n",
                "    #[\\Override] public function process(): float { return 1.0; }\n",
                "}\n",
                "\n",
                "class Helper {\n",
                "    public function help(): void { echo 'changed'; }\n",
                "    public function extra(): int { return 1; }\n",
                "}\n",
            ),
            // Remove extra from Helper.
            concat!(
                "<?php\n",
                "class Child extends Base {\n",
                "    #[\\Override] public function process(): float { return 1.0; }\n",
                "}\n",
                "\n",
                "class Helper {\n",
                "    public function help(): void { echo 'changed'; }\n",
                "}\n",
            ),
        ];

        for (i, edit) in edits.iter().enumerate() {
            db.update(FileId::new(b"src/Classes.php"), Cow::Owned(edit.as_bytes().to_vec()));
            service.update_database(db.read_only());
            service.analyze_incremental(None).expect("Incremental failed.");
            assert_matches_full(&service, &db, &format!("rapid edit {}", i + 1));
        }

        // Revert to original.
        db.update(FileId::new(b"src/Classes.php"), Cow::Owned(file_original.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "reverted to original");
    }

    /// Trait usage: class uses a trait, trait method changes.
    #[test]
    fn test_watch_trait_method_change() {
        let trait_v1 = "<?php\ntrait Greeter {\n    public function greet(): string { return 'hello'; }\n}\n";
        let class_code = "<?php\nclass MyClass {\n    use Greeter;\n    public function run(): string { return $this->greet(); }\n}\n";

        let mut db = make_database(vec![("src/Greeter.php", trait_v1), ("src/MyClass.php", class_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change trait method return type.
        let trait_v2 = "<?php\ntrait Greeter {\n    public function greet(): int { return 42; }\n}\n";
        db.update(FileId::new(b"src/Greeter.php"), Cow::Owned(trait_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "trait method return type changed");
    }

    /// Abstract class with concrete child — abstract method signature changes.
    #[test]
    fn test_watch_abstract_method_signature_change() {
        let abstract_v1 = "<?php\nabstract class Shape {\n    abstract public function area(): float;\n}\n";
        let concrete = "<?php\nclass Circle extends Shape {\n    public function area(): float { return 3.14; }\n}\n";

        let mut db = make_database(vec![("src/Shape.php", abstract_v1), ("src/Circle.php", concrete)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change abstract method return type to int — Circle's implementation is now incompatible.
        let abstract_v2 = "<?php\nabstract class Shape {\n    abstract public function area(): int;\n}\n";
        db.update(FileId::new(b"src/Shape.php"), Cow::Owned(abstract_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "abstract method return type changed");

        // Revert abstract method.
        db.update(FileId::new(b"src/Shape.php"), Cow::Owned(abstract_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "abstract method reverted");
    }

    /// Enum with methods — method signature change in enum.
    #[test]
    fn test_watch_enum_method_change() {
        let enum_v1 = concat!(
            "<?php\n",
            "enum Color: string {\n",
            "    case Red = 'red';\n",
            "    case Blue = 'blue';\n",
            "    public function label(): string { return $this->value; }\n",
            "}\n",
        );
        let user_code = "<?php\nfunction getLabel(): string { return Color::Red->label(); }\n";

        let mut db = make_database(vec![("src/Color.php", enum_v1), ("src/user.php", user_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Add a new case to enum.
        let enum_v2 = concat!(
            "<?php\n",
            "enum Color: string {\n",
            "    case Red = 'red';\n",
            "    case Blue = 'blue';\n",
            "    case Green = 'green';\n",
            "    public function label(): string { return $this->value; }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Color.php"), Cow::Owned(enum_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "enum case added");
    }

    /// Simultaneous changes to parent and child in the same cycle.
    #[test]
    fn test_watch_parent_and_child_change_simultaneously() {
        let base_v1 = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child_v1 = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n    private function unused(): void {}\n}\n";

        let mut db = make_database(vec![("src/Base.php", base_v1), ("src/Child.php", child_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Both change at the same time.
        let base_v2 = "<?php\nclass Base {\n    public function run(): int { return 42; }\n}\n";
        let child_v2 = "<?php\nclass Child extends Base {\n    public function run(): int { return 99; }\n    private function unused(): void {}\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "both parent and child changed");
    }

    /// Move a class from one file to another (delete from old, add to new).
    #[test]
    fn test_watch_move_class_between_files() {
        let file_a_v1 = concat!(
            "<?php\n",
            "class Foo {\n",
            "    public function bar(): string { return 'foo'; }\n",
            "}\n",
            "class Helper {\n",
            "    public function help(): void { echo (new Foo())->bar(); }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/a.php", file_a_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - both in a.php");

        // Move Foo to b.php.
        let file_a_v2 = "<?php\nclass Helper {\n    public function help(): void { echo (new Foo())->bar(); }\n}\n";
        let file_b = "<?php\nclass Foo {\n    public function bar(): string { return 'foo'; }\n}\n";
        db.update(FileId::new(b"src/a.php"), Cow::Owned(file_a_v2.as_bytes().to_vec()));
        db.add(File::new(
            Cow::Owned(b"src/b.php".to_vec()),
            FileType::Host,
            None,
            Cow::Owned(file_b.as_bytes().to_vec()),
        ));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "Foo moved to b.php");
    }

    /// Change a class from non-abstract to abstract.
    #[test]
    fn test_watch_class_becomes_abstract() {
        let class_v1 = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let user = "<?php\nfunction make(): Base { return new Base(); }\n";

        let mut db = make_database(vec![("src/Base.php", class_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - concrete class");

        // Make it abstract.
        let class_v2 = "<?php\nabstract class Base {\n    abstract public function run(): string;\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(class_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "class became abstract");
    }

    /// Property type changes in parent, child inherits.
    #[test]
    fn test_watch_property_type_change_in_parent() {
        let base_v1 = "<?php\nclass Base {\n    public string $name = 'default';\n    public function getName(): string { return $this->name; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function greet(): string { return 'Hello ' . $this->name; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base_v1), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change property type.
        let base_v2 = "<?php\nclass Base {\n    public int $name = 42;\n    public function getName(): int { return $this->name; }\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent property type changed");
    }

    /// Multiple files with issues; edit one, all others' issues must survive.
    #[test]
    fn test_watch_many_files_with_issues_edit_one() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child1 = "<?php\nclass Child1 extends Base {\n    public function run(): float { return 1.0; }\n}\n";
        let child2 = "<?php\nclass Child2 extends Base {\n    public function run(): int { return 42; }\n}\n";
        let child3 = "<?php\nclass Child3 extends Base {\n    public function run(): bool { return true; }\n}\n";

        let mut db = make_database(vec![
            ("src/Base.php", base),
            ("src/Child1.php", child1),
            ("src/Child2.php", child2),
            ("src/Child3.php", child3),
        ]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Edit only Child1 (body change) — Child2 and Child3 issues must persist.
        db.update(
            FileId::new(b"src/Child1.php"),
            Cow::Owned(
                b"<?php\nclass Child1 extends Base {\n    public function run(): float { echo 'x'; return 1.0; }\n}\n"
                    .to_vec(),
            ),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "edit Child1 body");

        // Edit only Child2 (signature change) — Child1 and Child3 issues must persist.
        db.update(
            FileId::new(b"src/Child2.php"),
            Cow::Owned(
                b"<?php\nclass Child2 extends Base {\n    #[\\Override] public function run(): int { return 42; }\n}\n"
                    .to_vec(),
            ),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "edit Child2 signature");
    }

    /// Trait used by two classes. Trait method return type changes — both users must be re-checked.
    #[test]
    fn test_watch_trait_used_by_multiple_classes() {
        let trait_v1 = "<?php\ntrait Logger {\n    public function log(): string { return 'log'; }\n}\n";
        let class_a =
            "<?php\nclass A {\n    use Logger;\n    public function run(): string { return $this->log(); }\n}\n";
        let class_b =
            "<?php\nclass B {\n    use Logger;\n    public function exec(): string { return $this->log(); }\n}\n";

        let mut db = make_database(vec![("src/Logger.php", trait_v1), ("src/A.php", class_a), ("src/B.php", class_b)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change trait method return type.
        let trait_v2 = "<?php\ntrait Logger {\n    public function log(): int { return 42; }\n}\n";
        db.update(FileId::new(b"src/Logger.php"), Cow::Owned(trait_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "trait return type changed");
    }

    /// Trait adds a new method — classes using the trait should see it.
    #[test]
    fn test_watch_trait_adds_method() {
        let trait_v1 = "<?php\ntrait Greet {\n    public function hello(): string { return 'hi'; }\n}\n";
        let class_code =
            "<?php\nclass MyClass {\n    use Greet;\n    public function run(): string { return $this->hello(); }\n}\n";

        let mut db = make_database(vec![("src/Greet.php", trait_v1), ("src/MyClass.php", class_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Add a method to trait.
        let trait_v2 = "<?php\ntrait Greet {\n    public function hello(): string { return 'hi'; }\n    public function goodbye(): int { return 0; }\n}\n";
        db.update(FileId::new(b"src/Greet.php"), Cow::Owned(trait_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "trait added method");
    }

    /// Trait removes a method that a class calls.
    #[test]
    fn test_watch_trait_removes_method_used_by_class() {
        let trait_v1 = "<?php\ntrait Helper {\n    public function assist(): string { return 'help'; }\n    public function other(): void {}\n}\n";
        let class_code = "<?php\nclass Worker {\n    use Helper;\n    public function work(): string { return $this->assist(); }\n}\n";

        let mut db = make_database(vec![("src/Helper.php", trait_v1), ("src/Worker.php", class_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Remove assist method from trait.
        let trait_v2 = "<?php\ntrait Helper {\n    public function other(): void {}\n}\n";
        db.update(FileId::new(b"src/Helper.php"), Cow::Owned(trait_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "trait method removed");
    }

    #[test]
    fn vendor_trait_member_removal_and_restore_match_full_analysis() {
        let vendor = b"<?php /** @property int $dynamic */
            trait Fields { public int $value = 1; public int $own = 1; public function run(): int { return 1; } }"
            .as_slice();
        let host = b"<?php class Holder {
                use Fields;
                public int $own = 1;
                public function own(): int { return $this->own; }
            }
            class Child extends Holder {}
            function value(Child $object): int { return $object->value; }
            function run(Child $object): int { return $object->run(); }";
        let name = b"vendor/Fields.php".as_slice();
        let id = FileId::new(name);
        let mut db =
            make_db_with_types(vec![(name, FileType::Vendored, vendor), (b"src/Holder.php", FileType::Host, host)]);
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();
        assert_matches_full(&service, &db, "initial");
        for (step, contents) in [
            ("members removed", Some(b"<?php trait Fields {}".as_slice())),
            ("members restored", Some(vendor)),
            ("package removed", None),
            ("package restored", Some(vendor)),
        ] {
            if let Some(contents) = contents {
                db.add(File::new(Cow::Borrowed(name), FileType::Vendored, None, Cow::Owned(contents.to_vec())));
            } else {
                assert!(db.delete(id));
            }
            service.update_database(db.read_only());
            service.analyze_incremental(Some(&[id])).unwrap();
            assert_matches_full(&service, &db, step);
            for class in ["holder", "child"] {
                let metadata = &service.codebase.class_likes[&mago_word::word(class)];
                let restored = contents == Some(vendor);
                assert_eq!(
                    metadata.inheritable_method_ids.contains_key(&mago_word::word("run")),
                    restored,
                    "{step}: {class}"
                );
                assert_eq!(
                    metadata.inheritable_property_ids.contains_key(&mago_word::word("$value")),
                    restored,
                    "{step}: {class}"
                );
                assert_eq!(
                    metadata.magic_property_ids.contains_key(&mago_word::word("$dynamic")),
                    restored,
                    "{step}: {class}"
                );
                assert!(metadata.inheritable_method_ids.contains_key(&mago_word::word("own")), "{step}: {class}");
                assert!(metadata.inheritable_property_ids.contains_key(&mago_word::word("$own")), "{step}: {class}");
            }
        }
    }

    #[test]
    fn vendor_mixin_cycles_do_not_accumulate_inherited_types() {
        use mago_codex::ttype::TType;

        let vendor = b"<?php
            /** @mixin ParentMixin */ class VendorBase {}
            /** @mixin TraitMixin */ trait VendorTrait {}"
            .as_slice();
        let host = b"<?php
            class ParentMixin {} class TraitMixin {} class OwnTraitMixin {} class OwnHostMixin {}
            /** @mixin OwnTraitMixin */ trait LocalTrait { use VendorTrait; }
            /** @mixin OwnHostMixin */ class Host extends VendorBase { use LocalTrait; }
            class Child extends Host {}";
        let name = b"vendor/mixins.php".as_slice();
        let id = FileId::new(name);
        let mut db =
            make_db_with_types(vec![(name, FileType::Vendored, vendor), (b"src/Host.php", FileType::Host, host)]);
        let mut service = make_watch_service(&db);
        service.analyze().unwrap();
        assert_matches_full(&service, &db, "initial mixins");
        for cycle in 0..3 {
            for restored in [false, true] {
                if restored {
                    db.add(File::new(Cow::Borrowed(name), FileType::Vendored, None, Cow::Borrowed(vendor)));
                } else {
                    assert!(db.delete(id));
                }
                service.update_database(db.read_only());
                service.analyze_incremental(Some(&[id])).unwrap();
                assert_matches_full(&service, &db, "vendor mixin cycle");
                for (class, without_vendor, inherited) in [("localtrait", 1, 1), ("host", 2, 2), ("child", 2, 2)] {
                    let mixins = &service.codebase.class_likes[&mago_word::word(class)].mixins;
                    let expected = without_vendor + if restored { inherited } else { 0 };
                    assert_eq!(mixins.len(), expected, "cycle={cycle}, restored={restored}, class={class}");
                }
                for (class, own) in [("localtrait", "OwnTraitMixin"), ("host", "OwnHostMixin")] {
                    let mixins = &service.codebase.class_likes[&mago_word::word(class)].mixins;
                    assert_eq!(mixins[0].type_union.get_id(), mago_word::word(own));
                }
            }
        }
    }

    /// Interface method signature changes — implementor becomes incompatible.
    #[test]
    fn test_watch_interface_method_signature_change() {
        let iface_v1 = "<?php\ninterface Renderable {\n    public function render(): string;\n}\n";
        let class_code =
            "<?php\nclass Page implements Renderable {\n    public function render(): string { return '<html>'; }\n}\n";

        let mut db = make_database(vec![("src/Renderable.php", iface_v1), ("src/Page.php", class_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Interface changes return type.
        let iface_v2 = "<?php\ninterface Renderable {\n    public function render(): int;\n}\n";
        db.update(FileId::new(b"src/Renderable.php"), Cow::Owned(iface_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "interface return type changed");

        // Revert.
        db.update(FileId::new(b"src/Renderable.php"), Cow::Owned(iface_v1.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "interface reverted");
    }

    /// Interface adds a new required method — implementor now missing it.
    #[test]
    fn test_watch_interface_adds_required_method() {
        let iface_v1 = "<?php\ninterface Cacheable {\n    public function getKey(): string;\n}\n";
        let class_code =
            "<?php\nclass Item implements Cacheable {\n    public function getKey(): string { return 'item'; }\n}\n";

        let mut db = make_database(vec![("src/Cacheable.php", iface_v1), ("src/Item.php", class_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Add required method to interface.
        let iface_v2 = "<?php\ninterface Cacheable {\n    public function getKey(): string;\n    public function getTtl(): int;\n}\n";
        db.update(FileId::new(b"src/Cacheable.php"), Cow::Owned(iface_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "interface added method");
    }

    /// Multiple interfaces — class implements two, one changes.
    #[test]
    fn test_watch_class_implements_multiple_interfaces_one_changes() {
        let iface_a = "<?php\ninterface Readable {\n    public function read(): string;\n}\n";
        let iface_b = "<?php\ninterface Writable {\n    public function write(string $data): void;\n}\n";
        let class_code = concat!(
            "<?php\n",
            "class File implements Readable, Writable {\n",
            "    public function read(): string { return 'data'; }\n",
            "    public function write(string $data): void { echo $data; }\n",
            "}\n",
        );

        let mut db = make_database(vec![
            ("src/Readable.php", iface_a),
            ("src/Writable.php", iface_b),
            ("src/File.php", class_code),
        ]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change Writable interface.
        let iface_b_v2 = "<?php\ninterface Writable {\n    public function write(string $data): int;\n}\n";
        db.update(FileId::new(b"src/Writable.php"), Cow::Owned(iface_b_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "one of two interfaces changed");
    }

    /// Parent constructor changes — child calling parent::__construct should be re-checked.
    #[test]
    fn test_watch_parent_constructor_changes() {
        let parent_v1 = "<?php\nclass Base {\n    public function __construct(public string $name) {}\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function __construct() { parent::__construct('default'); }\n}\n";

        let mut db = make_database(vec![("src/Base.php", parent_v1), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Parent adds required parameter.
        let parent_v2 =
            "<?php\nclass Base {\n    public function __construct(public string $name, public int $age) {}\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(parent_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent constructor added param");
    }

    /// Constructor promotion — property type changes via constructor.
    #[test]
    fn test_watch_constructor_promoted_property_type_change() {
        let class_v1 = "<?php\nclass Config {\n    public function __construct(public string $value) {}\n    public function get(): string { return $this->value; }\n}\n";
        let user = "<?php\nfunction useConfig(): string { return (new Config('x'))->get(); }\n";

        let mut db = make_database(vec![("src/Config.php", class_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change promoted property type.
        let class_v2 = "<?php\nclass Config {\n    public function __construct(public int $value) {}\n    public function get(): int { return $this->value; }\n}\n";
        db.update(FileId::new(b"src/Config.php"), Cow::Owned(class_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "promoted property type changed");
    }

    /// Class constant value/type changes.
    #[test]
    fn test_watch_class_constant_type_change() {
        let class_v1 = "<?php\nclass Settings {\n    public const string VERSION = '1.0';\n    public function getVersion(): string { return self::VERSION; }\n}\n";
        let user = "<?php\nfunction printVersion(): void { echo Settings::VERSION; }\n";

        let mut db = make_database(vec![("src/Settings.php", class_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change constant type.
        let class_v2 = "<?php\nclass Settings {\n    public const int VERSION = 2;\n    public function getVersion(): int { return self::VERSION; }\n}\n";
        db.update(FileId::new(b"src/Settings.php"), Cow::Owned(class_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "constant type changed");
    }

    /// A global constant built from another file's global constant changes.
    #[test]
    fn test_watch_global_constant_of_constant_change() {
        let base_v1 = "<?php\nconst DERIVED_SOURCE = 1;\n";
        let derived = "<?php\nconst DERIVED_FROM_SOURCE = DERIVED_SOURCE;\n";
        let user = "<?php\n/** @return 1 */\nfunction returns_derived_source(): int { return DERIVED_FROM_SOURCE; }\n";

        let mut db =
            make_database(vec![("src/base.php", base_v1), ("src/derived.php", derived), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        let base_v2 = "<?php\nconst DERIVED_SOURCE = 2;\n";
        db.update(FileId::new(b"src/base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "global constant changed");
    }

    /// A global constant read by a function in another file changes.
    #[test]
    fn test_watch_global_constant_read_change() {
        let base_v1 = "<?php\nconst DIRECT_SOURCE = 1;\n";
        let user = "<?php\n/** @return 1 */\nfunction returns_direct_source(): int { return DIRECT_SOURCE; }\n";

        let mut db = make_database(vec![("src/base.php", base_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        let base_v2 = "<?php\nconst DIRECT_SOURCE = 2;\n";
        db.update(FileId::new(b"src/base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "global constant changed");
    }

    #[test]
    fn removed_duplicate_declarations_match_full_analysis() {
        let user = "<?php function user(): int { return LIMIT; }";
        for (first, second) in [("src/a.php", "src/b.php"), ("src/b.php", "src/a.php")] {
            let mut database = make_database(vec![
                ("src/user.php", user),
                (first, "<?php const LIMIT = 'first';"),
                (second, "<?php const LIMIT = 'second';"),
            ]);
            let mut service = make_watch_service(&database);
            service.analyze().unwrap();

            database.update(FileId::new(first.as_bytes()), Cow::Borrowed(b"<?php"));
            service.update_database(database.read_only());
            service.analyze_incremental(None).unwrap();
            assert_matches_full(&service, &database, &format!("{first} without the constant"));
        }
    }

    #[test]
    fn issue_3257() {
        let finder = "<?php interface Finder {
            /**
             * @param string $id
             * @return int|null
             */
            public function find($id);
        }";
        let base = "<?php abstract class Base implements Finder {
            /** {@inheritdoc} */
            public function find($id) { return null; }
        }";
        let partly_documented_base = "<?php abstract class Base implements Finder {
            /**
             * {@inheritdoc}
             * @return int|null
             */
            public function find($id) { return null; }
        }";
        let items = "<?php class Items extends Base implements Manager {
            /** {@inheritdoc} */
            public function find($id) { return strlen($id); }
        }";
        for base in [base, partly_documented_base] {
            for manager_type in ["int", "int|null"] {
                let manager = format!(
                    "<?php interface Manager {{
                        /**
                         * @param string $id
                         * @return {manager_type}
                         */
                        public function find($id);
                    }}"
                );
                let mut database = make_database(vec![
                    ("src/Finder.php", finder),
                    ("src/Manager.php", &manager),
                    ("src/Base.php", base),
                    ("src/Items.php", items),
                ]);
                let mut service = make_watch_service(&database);
                service.analyze().unwrap();

                for edited in [
                    format!("{items} /* edited */"),
                    items.replace("return strlen", "$length = 1; return strlen"),
                    items.replace("}\n        }", "}\n public function other(): int { return 1; } }"),
                ] {
                    database.update(FileId::new(b"src/Items.php"), Cow::Owned(edited.clone().into_bytes()));
                    service.update_database(database.read_only());
                    service.analyze_incremental(None).unwrap();
                    assert_matches_full(&service, &database, &format!("{manager_type}, {base}, {edited}"));
                }
            }
        }
    }

    #[test]
    fn issue_3258() {
        let users = [
            "<?php function user(): int { return LIMIT; }",
            "<?php namespace App; function user(): int { return LIMIT; }",
            "<?php namespace App; function user(): int { return \\LIMIT; }",
            "<?php namespace App; final class User { public function get(): int { return LIMIT; } }",
            "<?php namespace App; echo strlen(LIMIT);",
            "<?php namespace Other; use const App\\LIMIT; echo strlen(LIMIT);",
        ];
        let steps = [
            "<?php const LIMIT = 1;",
            "<?php const LIMIT = 'text';",
            "<?php",
            "<?php define('LIMIT', 1);",
            "<?php define('LIMIT', 'text');",
            "<?php /** @deprecated */ define('LIMIT', 'text');",
            "<?php if (!defined('LIMIT')) { define('LIMIT', 'text'); }",
            "<?php define('LIMIT', 'text');",
            "<?php function boot(): void { define('LIMIT', 1); }",
            "<?php function boot(): void { define('LIMIT', 'text'); }",
            "<?php const BASE = 1; const LIMIT = BASE;",
            "<?php const BASE = 'text'; const LIMIT = BASE;",
            "<?php define('BASE', 1); define('LIMIT', BASE);",
            "<?php define('BASE', 'text'); define('LIMIT', BASE);",
            "<?php namespace App; const LIMIT = 1;",
            "<?php define('App\\LIMIT', 'text');",
            "<?php const OTHER = 1;",
            "<?php const LIMIT = 1;",
        ];
        for user in users {
            for global in ["<?php", "<?php const LIMIT = 'global';", "<?php define('LIMIT', 'global');"] {
                let mut database =
                    make_database(vec![("src/user.php", user), ("src/a.php", "<?php"), ("src/b.php", global)]);
                let mut service = make_watch_service(&database);
                service.analyze().unwrap();

                for step in steps {
                    database.update(FileId::new(b"src/a.php"), Cow::Borrowed(step.as_bytes()));
                    service.update_database(database.read_only());
                    service.analyze_incremental(None).unwrap();
                    assert_matches_full(&service, &database, &format!("{user} with {global}, after {step}"));
                }
            }
        }
    }

    #[test]
    fn issue_3258_files_that_come_and_go() {
        let user = "<?php namespace App; function user(): int { return LIMIT; }";
        for declaration in ["<?php const LIMIT = 'text';", "<?php define('LIMIT', 'text');"] {
            let mut database = make_database(vec![("src/user.php", user)]);
            let mut service = make_watch_service(&database);
            service.analyze().unwrap();
            for round in 0..2 {
                database.add(File::new(
                    Cow::Borrowed(b"src/limit.php"),
                    FileType::Host,
                    None,
                    Cow::Borrowed(declaration.as_bytes()),
                ));
                service.update_database(database.read_only());
                service.analyze_incremental(None).unwrap();
                assert_matches_full(&service, &database, &format!("{declaration} added, round {round}"));

                database.delete(FileId::new(b"src/limit.php"));
                service.update_database(database.read_only());
                service.analyze_incremental(None).unwrap();
                assert_matches_full(&service, &database, &format!("{declaration} deleted, round {round}"));
            }
        }
    }

    /// Enum case added/removed.
    #[test]
    fn test_watch_enum_case_added_removed() {
        let enum_v1 = "<?php\nenum Status: string {\n    case Active = 'active';\n    case Inactive = 'inactive';\n}\n";
        let user = "<?php\nfunction getStatus(): Status { return Status::Active; }\n";

        let mut db = make_database(vec![("src/Status.php", enum_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Add a case.
        let enum_v2 = "<?php\nenum Status: string {\n    case Active = 'active';\n    case Inactive = 'inactive';\n    case Pending = 'pending';\n}\n";
        db.update(FileId::new(b"src/Status.php"), Cow::Owned(enum_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "enum case added");

        // Remove a case.
        let enum_v3 = "<?php\nenum Status: string {\n    case Active = 'active';\n}\n";
        db.update(FileId::new(b"src/Status.php"), Cow::Owned(enum_v3.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "enum cases removed");
    }

    /// File with multiple functions — one changes signature, other's issues preserved.
    #[test]
    fn test_watch_multi_function_file_one_changes() {
        let file_v1 = concat!(
            "<?php\n",
            "function alpha(): int { return 'not_int'; }\n",
            "function beta(): string { return 42; }\n",
        );

        let mut db = make_database(vec![("src/funcs.php", file_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - both have issues");

        // Change alpha's signature — beta's issues must persist.
        let file_v2 = concat!(
            "<?php\n",
            "function alpha(): string { return 'now_correct'; }\n",
            "function beta(): string { return 42; }\n",
        );
        db.update(FileId::new(b"src/funcs.php"), Cow::Owned(file_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "alpha changed, beta preserved");
    }

    /// Mixed functions and classes in the same file.
    #[test]
    fn test_watch_mixed_functions_and_classes() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let file_v1 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function run(): float { return 1.0; }\n",
            "}\n",
            "function standalone(): int { return 'oops'; }\n",
        );

        let mut db = make_database(vec![("src/Base.php", base), ("src/mixed.php", file_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change standalone function signature.
        let file_v2 = concat!(
            "<?php\n",
            "class Child extends Base {\n",
            "    public function run(): float { return 1.0; }\n",
            "}\n",
            "function standalone(): string { return 'fixed'; }\n",
        );
        db.update(FileId::new(b"src/mixed.php"), Cow::Owned(file_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "function changed, class issues preserved");
    }

    /// Method visibility changes from public to private.
    #[test]
    fn test_watch_method_visibility_change() {
        let class_v1 = "<?php\nclass Service {\n    public function doWork(): void { echo 'work'; }\n}\n";
        let user = "<?php\nfunction callService(): void { (new Service())->doWork(); }\n";

        let mut db = make_database(vec![("src/Service.php", class_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - public");

        // Make method private.
        let class_v2 = "<?php\nclass Service {\n    private function doWork(): void { echo 'work'; }\n}\n";
        db.update(FileId::new(b"src/Service.php"), Cow::Owned(class_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "method became private");
    }

    /// Class becomes final — existing child should error.
    #[test]
    fn test_watch_class_becomes_final() {
        let base_v1 = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base_v1), ("src/Child.php", child)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - non-final");

        // Make base final.
        let base_v2 = "<?php\nfinal class Base {\n    public function run(): string { return 'ok'; }\n}\n";
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "base became final");
    }

    /// Method becomes static.
    #[test]
    fn test_watch_method_becomes_static() {
        let class_v1 = "<?php\nclass Math {\n    public function add(int $a, int $b): int { return $a + $b; }\n}\n";
        let user = "<?php\nfunction calc(): int { return (new Math())->add(1, 2); }\n";

        let mut db = make_database(vec![("src/Math.php", class_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Make method static.
        let class_v2 =
            "<?php\nclass Math {\n    public static function add(int $a, int $b): int { return $a + $b; }\n}\n";
        db.update(FileId::new(b"src/Math.php"), Cow::Owned(class_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "method became static");
    }

    /// Four-level inheritance: change at top cascades all the way down.
    #[test]
    fn test_watch_four_level_inheritance_cascade() {
        let l1 = "<?php\nclass L1 {\n    public function method(): string { return 'l1'; }\n}\n";
        let l2 = "<?php\nclass L2 extends L1 {\n    public function method(): string { return 'l2'; }\n}\n";
        let l3 = "<?php\nclass L3 extends L2 {\n    public function method(): string { return 'l3'; }\n}\n";
        let l4 = "<?php\nclass L4 extends L3 {\n    public function method(): string { return 'l4'; }\n}\n";

        let mut db =
            make_database(vec![("src/L1.php", l1), ("src/L2.php", l2), ("src/L3.php", l3), ("src/L4.php", l4)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change L1 return type.
        db.update(
            FileId::new(b"src/L1.php"),
            Cow::Owned(b"<?php\nclass L1 {\n    public function method(): int { return 1; }\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "L1 return type changed — cascade to L2/L3/L4");
    }

    /// Diamond pattern: class implements two interfaces with same method, interface changes.
    #[test]
    fn test_watch_diamond_interfaces() {
        let iface_a = "<?php\ninterface A {\n    public function process(): string;\n}\n";
        let iface_b = "<?php\ninterface B {\n    public function process(): string;\n}\n";
        let class_code =
            "<?php\nclass Impl implements A, B {\n    public function process(): string { return 'ok'; }\n}\n";

        let mut db = make_database(vec![("src/A.php", iface_a), ("src/B.php", iface_b), ("src/Impl.php", class_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change interface A return type — now class is incompatible with A.
        db.update(
            FileId::new(b"src/A.php"),
            Cow::Owned(b"<?php\ninterface A {\n    public function process(): int;\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "interface A changed in diamond");
    }

    /// Class extends parent AND implements interface — both change.
    #[test]
    fn test_watch_class_with_parent_and_interface_both_change() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'base'; }\n}\n";
        let iface = "<?php\ninterface HasId {\n    public function getId(): int;\n}\n";
        let class_code = concat!(
            "<?php\n",
            "class Entity extends Base implements HasId {\n",
            "    public function run(): string { return 'entity'; }\n",
            "    public function getId(): int { return 1; }\n",
            "}\n",
        );

        let mut db =
            make_database(vec![("src/Base.php", base), ("src/HasId.php", iface), ("src/Entity.php", class_code)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Both parent and interface change simultaneously.
        db.update(
            FileId::new(b"src/Base.php"),
            Cow::Owned(b"<?php\nclass Base {\n    public function run(): int { return 42; }\n}\n".to_vec()),
        );
        db.update(
            FileId::new(b"src/HasId.php"),
            Cow::Owned(b"<?php\ninterface HasId {\n    public function getId(): string;\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent and interface both changed");
    }

    /// One parent, many children. Parent changes — all children must be re-checked.
    #[test]
    fn test_watch_one_parent_many_children() {
        let base = "<?php\nclass Base {\n    public function method(): string { return 'base'; }\n}\n";
        let c1 = "<?php\nclass C1 extends Base {\n    public function method(): string { return 'c1'; }\n}\n";
        let c2 = "<?php\nclass C2 extends Base {\n    public function method(): string { return 'c2'; }\n}\n";
        let c3 = "<?php\nclass C3 extends Base {\n    public function method(): string { return 'c3'; }\n}\n";

        let mut db =
            make_database(vec![("src/Base.php", base), ("src/C1.php", c1), ("src/C2.php", c2), ("src/C3.php", c3)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Parent changes return type — all children become incompatible.
        db.update(
            FileId::new(b"src/Base.php"),
            Cow::Owned(b"<?php\nclass Base {\n    public function method(): int { return 1; }\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent changed — all children affected");
    }

    /// Two files with only functions. One function's return type changes.
    #[test]
    fn test_watch_standalone_function_return_type_cascade() {
        let lib = "<?php\nfunction helper(): int { return 42; }\n";
        let caller = "<?php\nfunction caller(): int { return helper() + 1; }\n";

        let mut db = make_database(vec![("src/lib.php", lib), ("src/caller.php", caller)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Change helper return type.
        db.update(
            FileId::new(b"src/lib.php"),
            Cow::Owned(b"<?php\nfunction helper(): string { return 'nope'; }\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "function return type changed");

        // Revert.
        db.update(FileId::new(b"src/lib.php"), Cow::Owned(lib.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "function reverted");
    }

    /// Create a class, add a child in another cycle, then modify parent, then delete child.
    #[test]
    fn test_watch_lifecycle_create_inherit_modify_delete() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial — base only");

        // Add a child.
        let child = "<?php\nclass Child extends Base {\n    public function run(): string { return 'child'; }\n    private function secret(): void {}\n}\n";
        db.add(File::new(
            Cow::Owned(b"src/Child.php".to_vec()),
            FileType::Host,
            None,
            Cow::Owned(child.as_bytes().to_vec()),
        ));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child added");

        // Modify parent return type.
        db.update(
            FileId::new(b"src/Base.php"),
            Cow::Owned(b"<?php\nclass Base {\n    public function run(): int { return 42; }\n}\n".to_vec()),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent modified after child added");

        // Delete child.
        db.delete(FileId::new(b"src/Child.php"));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child deleted");

        // Revert parent.
        db.update(FileId::new(b"src/Base.php"), Cow::Owned(base.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "parent reverted after child deleted");
    }

    /// Back-to-back file additions then deletion of all at once.
    #[test]
    fn test_watch_add_multiple_files_then_delete_all() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";

        let mut db = make_database(vec![("src/Base.php", base)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Add three children at once.
        for name in ["src/A.php", "src/B.php", "src/C.php"] {
            let content = format!(
                "<?php\nclass {} extends Base {{\n    public function run(): float {{ return 1.0; }}\n}}\n",
                &name[4..5]
            );
            db.add(File::new(
                Cow::Owned(name.as_bytes().to_vec()),
                FileType::Host,
                None,
                Cow::Owned(content.into_bytes()),
            ));
        }
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "three children added");

        // Delete all three at once.
        for name in ["src/A.php", "src/B.php", "src/C.php"] {
            db.delete(FileId::new(name.as_bytes()));
        }
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "all children deleted");
    }

    /// Swap class between two files (move A→B and B→A simultaneously).
    #[test]
    fn test_watch_swap_classes_between_files() {
        let file_a_v1 = "<?php\nclass Alpha {\n    public function name(): string { return 'alpha'; }\n}\n";
        let file_b_v1 = "<?php\nclass Beta {\n    public function name(): string { return 'beta'; }\n}\n";
        let user = "<?php\nfunction test(): string { return (new Alpha())->name() . (new Beta())->name(); }\n";

        let mut db = make_database(vec![("src/a.php", file_a_v1), ("src/b.php", file_b_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Swap: Alpha goes to b.php, Beta goes to a.php.
        let file_a_v2 = "<?php\nclass Beta {\n    public function name(): string { return 'beta'; }\n}\n";
        let file_b_v2 = "<?php\nclass Alpha {\n    public function name(): string { return 'alpha'; }\n}\n";
        db.update(FileId::new(b"src/a.php"), Cow::Owned(file_a_v2.as_bytes().to_vec()));
        db.update(FileId::new(b"src/b.php"), Cow::Owned(file_b_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "classes swapped between files");
    }

    /// Rename a class (old class disappears, new class appears in same file).
    #[test]
    fn test_watch_rename_class() {
        let file_v1 = "<?php\nclass OldName {\n    public function run(): string { return 'ok'; }\n}\n";
        let user = "<?php\nfunction test(): string { return (new OldName())->run(); }\n";

        let mut db = make_database(vec![("src/class.php", file_v1), ("src/user.php", user)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Rename class.
        let file_v2 = "<?php\nclass NewName {\n    public function run(): string { return 'ok'; }\n}\n";
        db.update(FileId::new(b"src/class.php"), Cow::Owned(file_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "class renamed");
    }

    /// Rapid alternation: delete, re-add, modify, revert over multiple cycles.
    #[test]
    fn test_watch_chaotic_lifecycle() {
        let base = "<?php\nclass Base {\n    public function run(): string { return 'ok'; }\n}\n";
        let child_original = "<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n    private function unused(): void {}\n}\n";

        let mut db = make_database(vec![("src/Base.php", base), ("src/Child.php", child_original)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Delete child.
        db.delete(FileId::new(b"src/Child.php"));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child deleted");

        // Re-add child with different content.
        db.add(File::new(
            Cow::Owned(b"src/Child.php".to_vec()),
            FileType::Host,
            None,
            Cow::Owned(
                b"<?php\nclass Child extends Base {\n    public function run(): string { return 'compatible'; }\n}\n"
                    .to_vec(),
            ),
        ));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child re-added compatible");

        // Modify child to be incompatible again.
        db.update(FileId::new(b"src/Child.php"), Cow::Owned(child_original.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "child made incompatible again");

        // Modify base at the same time as child.
        db.update(
            FileId::new(b"src/Base.php"),
            Cow::Owned(b"<?php\nclass Base {\n    public function run(): float { return 0.5; }\n}\n".to_vec()),
        );
        db.update(
            FileId::new(b"src/Child.php"),
            Cow::Owned(
                b"<?php\nclass Child extends Base {\n    public function run(): float { return 1.0; }\n}\n".to_vec(),
            ),
        );
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "both changed to be compatible");
    }

    /// Body-only change in a file with a closure whose parameter references another class.
    /// Reproduces a bug where closure/arrow function type references were never populated
    /// in the targeted incremental path, leaving TReference::Symbol entries unresolved.
    #[test]
    fn test_watch_body_change_closure_with_typed_param() {
        let exception_class = "<?php\nclass MyException extends \\Exception {\n    public function getDetails(): string { return 'details'; }\n}\n";
        let service_v1 = concat!(
            "<?php\nclass Service {\n",
            "    public function run(): void {\n",
            "        $handler = function(MyException $e): string {\n",
            "            return $e->getDetails();\n",
            "        };\n",
            "    }\n",
            "}\n",
        );

        let mut db = make_database(vec![("src/MyException.php", exception_class), ("src/Service.php", service_v1)]);
        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial");

        // Body-only change: modify the closure body but keep the signature identical.
        let service_v2 = concat!(
            "<?php\nclass Service {\n",
            "    public function run(): void {\n",
            "        $handler = function(MyException $e): string {\n",
            "            return $e->getDetails() . ' extra';\n",
            "        };\n",
            "    }\n",
            "}\n",
        );
        db.update(FileId::new(b"src/Service.php"), Cow::Owned(service_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "body change in closure with typed param");
    }

    fn make_db_with_types(files: Vec<(&[u8], FileType, &[u8])>) -> Database<'static> {
        let config = DatabaseConfiguration {
            workspace: Cow::Owned(Path::new("/test").to_path_buf()),
            paths: vec![Cow::Borrowed(b"src")],
            includes: vec![],
            patches: vec![],
            excludes: vec![],
            extensions: vec![Cow::Borrowed(b"php")],
            glob: mago_database::GlobSettings::default(),
        };
        let mut db = Database::new(config);
        for (name, file_type, contents) in files {
            db.add(File::new(Cow::Owned(name.to_vec()), file_type, None, Cow::Owned(contents.to_vec())));
        }
        db
    }

    fn make_parent_binding_database() -> Database<'static> {
        make_db_with_types(vec![
            (b"vendor/lib.php", FileType::Vendored, include_bytes!("../../tests/fixtures/issue_2469/vendor.php")),
            (b"patches/lib.php", FileType::Patch, include_bytes!("../../tests/fixtures/issue_2469/patch.php")),
            (b"src/example.php", FileType::Host, include_bytes!("../../tests/fixtures/issue_2469/source.php")),
        ])
    }

    #[test]
    fn test_watch_patch_parent_bindings_changed_and_deleted() {
        let mut db = make_parent_binding_database();
        let mut service = make_watch_service(&db);
        let initial = service.analyze().expect("Initial analysis failed.");
        assert!(initial.issues.is_empty(), "{:?}", initial.issues);
        assert_matches_full(&service, &db, "patched parent bindings");

        let patch_id = FileId::new(b"patches/lib.php");
        for (contents, expect_issues) in [
            (include_bytes!("../../tests/fixtures/issue_2469/patch_changed.php").as_slice(), true),
            (include_bytes!("../../tests/fixtures/issue_2469/patch.php").as_slice(), false),
        ] {
            db.update(patch_id, Cow::Borrowed(contents));
            service.update_database(db.read_only());
            let result = service.analyze_incremental(Some(&[patch_id])).expect("Incremental analysis failed.");
            assert_eq!(!result.issues.is_empty(), expect_issues, "{:?}", result.issues);
            assert_matches_full(&service, &db, "changed parent bindings");
        }

        db.delete(patch_id);
        service.update_database(db.read_only());
        let result = service.analyze_incremental(None).expect("Analysis after patch removal failed.");
        assert!(!result.issues.is_empty());
        assert_matches_full(&service, &db, "removed parent bindings patch");

        db.add(File::new(
            Cow::Borrowed(b"patches/lib.php"),
            FileType::Patch,
            None,
            Cow::Borrowed(include_bytes!("../../tests/fixtures/issue_2469/patch.php")),
        ));
        service.update_database(db.read_only());
        let result = service.analyze_incremental(Some(&[patch_id])).expect("Analysis after patch restore failed.");
        assert!(result.issues.is_empty(), "{:?}", result.issues);
        assert_matches_full(&service, &db, "restored parent bindings patch");
    }

    #[test]
    fn test_watch_vendor_parent_bindings_reapply_patch() {
        let mut db = make_parent_binding_database();
        let mut service = make_watch_service(&db);
        assert!(service.analyze().expect("Initial analysis failed.").issues.is_empty());

        let vendor_id = FileId::new(b"vendor/lib.php");
        for contents in [
            include_bytes!("../../tests/fixtures/issue_2469/vendor_changed.php").as_slice(),
            include_bytes!("../../tests/fixtures/issue_2469/vendor.php").as_slice(),
        ] {
            db.update(vendor_id, Cow::Borrowed(contents));
            service.update_database(db.read_only());
            let result = service.analyze_incremental(Some(&[vendor_id])).expect("Incremental analysis failed.");
            assert!(result.issues.is_empty(), "{:?}", result.issues);
            assert_matches_full(&service, &db, "vendor parent bindings changed");
        }
    }

    /// After a patch changes its declared return type, host classes that override
    /// the patched method must be re-analyzed against the new type.
    #[test]
    fn test_watch_patch_return_type_change_propagates_to_host() {
        let vendor = b"<?php\nclass VendorBase {\n    public function compute(): mixed {}\n}\n";
        let patch_v1 = b"<?php\nclass VendorBase {\n    public function compute(): string {}\n}\n";
        let host =
            b"<?php\nclass MyImpl extends VendorBase {\n    public function compute(): string { return 'hello'; }\n}\n";

        let mut db = make_db_with_types(vec![
            (b"vendor/VendorBase.php", FileType::Vendored, vendor),
            (b"patches/VendorBase.php", FileType::Patch, patch_v1),
            (b"src/MyImpl.php", FileType::Host, host),
        ]);

        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - patches declare string return");

        // Patch changes declared return type from string to int — child's string override is now incompatible.
        let patch_v2 = "<?php\nclass VendorBase {\n    public function compute(): int {}\n}\n";
        db.update(FileId::new(b"patches/VendorBase.php"), Cow::Owned(patch_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        {
            let mut fresh = make_watch_service(&db);
            let full = fresh.analyze().expect("Full analysis failed.");
            assert!(!full.issues.is_empty(), "Expected at least one issue after patch changes return type to int");
        }
        assert_matches_full(&service, &db, "patch changed return type to int");

        // Revert patch.
        db.update(FileId::new(b"patches/VendorBase.php"), Cow::Owned(patch_v1.to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "patch reverted to string");
    }

    /// Same scenario but the patch only changes its PHPDoc return annotation, not the PHP return
    /// type hint. The file-signature differ would see no change (signature_hash unchanged), so the
    /// patch-change fix must inject the patched symbols into diff.get_changed() to trigger cascade.
    #[test]
    fn test_watch_patch_phpdoc_only_change_propagates_to_host() {
        let vendor = b"<?php\nclass VendorBase {\n    public function compute(): mixed {}\n}\n";
        let patch_v1 =
            b"<?php\nclass VendorBase {\n    /** @return string */\n    public function compute(): mixed {}\n}\n";
        let host =
            b"<?php\nclass MyImpl extends VendorBase {\n    public function compute(): string { return 'hello'; }\n}\n";

        let mut db = make_db_with_types(vec![
            (b"vendor/VendorBase.php", FileType::Vendored, vendor),
            (b"patches/VendorBase.php", FileType::Patch, patch_v1),
            (b"src/MyImpl.php", FileType::Host, host),
        ]);

        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - patch phpdoc says string");

        // Change only the PHPDoc annotation — PHP return hint stays mixed.
        let patch_v2 =
            "<?php\nclass VendorBase {\n    /** @return int */\n    public function compute(): mixed {}\n}\n";
        db.update(FileId::new(b"patches/VendorBase.php"), Cow::Owned(patch_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        {
            let mut fresh = make_watch_service(&db);
            let full = fresh.analyze().expect("Full analysis failed.");
            assert!(!full.issues.is_empty(), "Expected at least one issue after patch PHPDoc changes to @return int");
        }
        assert_matches_full(&service, &db, "patch phpdoc changed to int");

        // Revert.
        db.update(FileId::new(b"patches/VendorBase.php"), Cow::Owned(patch_v1.to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "patch phpdoc reverted to string");
    }

    /// Deleting a patch must revert the refinements it folded into the vendor baseline. The patch
    /// changes `compute()`'s return type to `int`, which makes the host's `return $v->compute()`
    /// (declared `string`) an error. Once the patch file is gone the vendor's `string` is restored
    /// and the error must clear — a stale patched type would keep it.
    #[test]
    fn test_watch_patch_deleted_reverts_to_vendor() {
        let vendor = b"<?php\nclass VendorBase {\n    public function compute(): string { return ''; }\n}\n";
        let patch = b"<?php\nclass VendorBase {\n    public function compute(): int {}\n}\n";
        let host = b"<?php\nclass MyImpl {\n    public function run(VendorBase $v): string {\n        return $v->compute();\n    }\n}\n";

        let mut db = make_db_with_types(vec![
            (b"vendor/VendorBase.php", FileType::Vendored, vendor),
            (b"patches/VendorBase.php", FileType::Patch, patch),
            (b"src/MyImpl.php", FileType::Host, host),
        ]);

        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        {
            let mut fresh = make_watch_service(&db);
            let full = fresh.analyze().expect("Full analysis failed.");
            assert!(!full.issues.is_empty(), "Expected a return-type error while the patch makes compute() return int");
        }
        assert_matches_full(
            &service,
            &db,
            "initial - patch makes compute() return int, host returning it as string is an error",
        );

        // Delete the patch — compute() reverts to the vendor's `string`, so the host is correct again.
        db.delete(FileId::new(b"patches/VendorBase.php"));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "patch deleted, return-type error must clear");
    }

    /// Mirrors the user's play directory: Base (vendor) → Child extends Base (vendor, no method)
    /// → patch refines Child with @return bool → Borked extends Child returning 123 (host).
    /// Changing the patch's @return bool to @return int must clear the type-mismatch error.
    #[test]
    fn test_watch_patch_application_on_intermediate_class() {
        let vendor = b"<?php\nclass Base {\n    /** @return mixed */\n    public function does_it() { return 4; }\n}\nclass Child extends Base {\n}\n";
        let patch_v1 =
            b"<?php\nclass Child extends Base {\n    /** @return bool */\n    abstract public function does_it();\n}\n";
        let host = b"<?php\nclass Borked extends Child {\n    public function does_it() { return 123; }\n}\n";

        let mut db = make_db_with_types(vec![
            (b"vendor/vendor.php", FileType::Vendored, vendor),
            (b"patches/patches.php", FileType::Patch, patch_v1),
            (b"src/Borked.php", FileType::Host, host),
        ]);

        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - patch says @return bool, 123 is an error");

        // Patch changes @return bool to @return int — Borked returning 123 is now compatible.
        let patch_v2 =
            "<?php\nclass Child extends Base {\n    /** @return int */\n    abstract public function does_it();\n}\n";
        db.update(FileId::new(b"patches/patches.php"), Cow::Owned(patch_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "patch phpdoc changed to @return int, type-mismatch should clear");

        // Revert.
        db.update(FileId::new(b"patches/patches.php"), Cow::Owned(patch_v1.to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "patch reverted to @return bool, error should return");
    }

    /// When a vendor file is updated to remove a method that a patch overrides, the patch
    /// is now introducing a method that does not exist in the vendor and must be flagged.
    #[test]
    fn test_watch_vendor_removes_method_patch_becomes_new_method() {
        let vendor_v1 = b"<?php\nclass VendorClass {\n    public function existing(): void {}\n    public function willDisappear(): void {}\n}\n";
        let patch =
            b"<?php\nclass VendorClass {\n    public function willDisappear(): string { return 'patched'; }\n}\n";

        let mut db = make_db_with_types(vec![
            (b"vendor/VendorClass.php", FileType::Vendored, vendor_v1),
            (b"patches/VendorClass.php", FileType::Patch, patch),
        ]);

        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - patch overrides existing vendor method, no error");

        // Vendor removes the method — patch now introduces a brand-new method and must be flagged.
        let vendor_v2 = "<?php\nclass VendorClass {\n    public function existing(): void {}\n}\n";
        db.update(FileId::new(b"vendor/VendorClass.php"), Cow::Owned(vendor_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        {
            let mut fresh = make_watch_service(&db);
            let full = fresh.analyze().expect("Full analysis failed.");
            assert!(
                !full.issues.is_empty(),
                "Expected patch-introduces-new-method issue after vendor removes the method"
            );
        }
        assert_matches_full(&service, &db, "vendor removed method, patch must be flagged");

        // Revert vendor — patch is patching an existing method again, no error.
        db.update(FileId::new(b"vendor/VendorClass.php"), Cow::Owned(vendor_v1.to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "vendor reverted, patch-introduces-new-method clears");
    }

    /// Same as the class-method case but for a free function: vendor removes a function that
    /// the patch targets, so the patch is now introducing a function that does not exist.
    #[test]
    fn test_watch_vendor_removes_function_patch_becomes_orphan() {
        let vendor_v1 =
            b"<?php\nfunction vendor_existing(): void {}\nfunction vendor_will_disappear(): string { return 'hi'; }\n";
        let patch = b"<?php\n/** @return non-empty-string */\nfunction vendor_will_disappear(): string {}\n";

        let mut db = make_db_with_types(vec![
            (b"vendor/funcs.php", FileType::Vendored, vendor_v1),
            (b"patches/funcs.php", FileType::Patch, patch),
        ]);

        let mut service = make_watch_service(&db);
        service.analyze().expect("Initial analysis failed.");
        assert_matches_full(&service, &db, "initial - patch overrides existing vendor function, no error");

        // Vendor removes the function — patch is now an orphan and must be flagged.
        let vendor_v2 = "<?php\nfunction vendor_existing(): void {}\n";
        db.update(FileId::new(b"vendor/funcs.php"), Cow::Owned(vendor_v2.as_bytes().to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        {
            let mut fresh = make_watch_service(&db);
            let full = fresh.analyze().expect("Full analysis failed.");
            assert!(!full.issues.is_empty(), "Expected orphan-patch-function issue after vendor removes the function");
        }
        assert_matches_full(&service, &db, "vendor removed function, patch must be flagged as orphan");

        // Revert vendor — patch targets an existing function again, no error.
        db.update(FileId::new(b"vendor/funcs.php"), Cow::Owned(vendor_v1.to_vec()));
        service.update_database(db.read_only());
        service.analyze_incremental(None).expect("Incremental failed.");
        assert_matches_full(&service, &db, "vendor reverted, orphan-patch-function clears");
    }

    /// A patch whose parameter names do not line up with the original would apply its refined
    /// types to the wrong parameters by position. That can signal a wrong parameter order or a
    /// patch drifting out of sync with the vendor, so the patch is skipped and the mismatch is
    /// reported rather than misapplied silently.
    #[test]
    fn test_watch_patch_parameter_name_mismatch_is_rejected() {
        let vendor = b"<?php\nfunction vendor_fn(string $a, int $b): void {}\n";
        // The patch renames the first parameter, so position 1 no longer matches by name.
        let patch =
            b"<?php\n/** @param non-empty-string $renamed */\nfunction vendor_fn(string $renamed, int $b): void {}\n";

        let db = make_db_with_types(vec![
            (b"vendor/funcs.php", FileType::Vendored, vendor),
            (b"patches/funcs.php", FileType::Patch, patch),
        ]);

        let mut service = make_watch_service(&db);
        let result = service.analyze().expect("Initial analysis failed.");
        assert!(
            result.issues.iter().any(|i| i.code.as_deref() == Some("patch-function-parameter-name-mismatch")),
            "Expected a parameter-name-mismatch diagnostic, got: {:?}",
            result.issues.iter().map(|i| i.code.clone()).collect::<Vec<_>>()
        );
    }
}
