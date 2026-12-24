use std::sync::Arc;
use std::sync::OnceLock;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::Ordering::Relaxed;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use foldhash::HashSet;
use rayon::prelude::*;

use mago_allocator::LocalArena;
use mago_analyzer::Analyzer;
use mago_analyzer::analysis_result::AnalysisResult;
use mago_analyzer::analysis_result::LateSymbolReferenceIssueReconciler;
use mago_analyzer::error::AnalysisError;
use mago_analyzer::external::AFTER_FILE_ANALYSIS_BATCH_SIZE;
use mago_analyzer::external::FileAnalysisSnapshot;
use mago_analyzer::plugin::PluginRegistry;
use mago_analyzer::settings::Settings;
#[cfg(not(target_arch = "wasm32"))]
use mago_analyzer::telemetry as analyzer_telemetry;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::populator::populate_codebase;
use mago_codex::reference::SymbolReferences;
use mago_codex::scanner::scan_program;
use mago_database::DatabaseReader;
use mago_database::ReadDatabase;
use mago_database::file::File;
use mago_database::file::FileId;
use mago_names::resolver::NameResolver;
use mago_reporting::CompiledIgnoreSet;
use mago_reporting::Issue;
use mago_reporting::IssueCollection;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file_borrowed_with_settings;
use mago_syntax::settings::ParserSettings;
use mago_word::WordSet;

use crate::error::OrchestratorError;
use crate::service::issue_reconciliation::DeferredIssueReconciler;
use crate::service::pipeline::ParallelPipeline;
use crate::service::pipeline::Reducer;
#[cfg(not(target_arch = "wasm32"))]
use crate::service::telemetry::AnalysisPhaseTelemetry;

pub struct AnalysisService {
    database: ReadDatabase,
    codebase: CodebaseMetadata,
    symbol_references: SymbolReferences,
    settings: Settings,
    parser_settings: ParserSettings,
    use_progress_bars: bool,
    plugin_registry: Arc<PluginRegistry>,
    ignore_set: Arc<CompiledIgnoreSet>,
}

impl std::fmt::Debug for AnalysisService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnalysisService")
            .field("database", &self.database)
            .field("codebase", &self.codebase)
            .field("symbol_references", &self.symbol_references)
            .field("settings", &self.settings)
            .field("parser_settings", &self.parser_settings)
            .field("use_progress_bars", &self.use_progress_bars)
            .field("plugin_registry", &self.plugin_registry)
            .field("ignore_set", &self.ignore_set)
            .finish()
    }
}

impl AnalysisService {
    #[must_use]
    pub fn new(
        database: ReadDatabase,
        codebase: CodebaseMetadata,
        symbol_references: SymbolReferences,
        settings: Settings,
        parser_settings: ParserSettings,
        use_progress_bars: bool,
        plugin_registry: Arc<PluginRegistry>,
    ) -> Self {
        Self {
            database,
            codebase,
            symbol_references,
            settings,
            parser_settings,
            use_progress_bars,
            plugin_registry,
            ignore_set: Arc::default(),
        }
    }

    #[must_use]
    pub fn with_ignore_set(mut self, ignore_set: Arc<CompiledIgnoreSet>) -> Self {
        self.ignore_set = ignore_set;
        self
    }

    /// Analyzes a single file synchronously without using parallel processing.
    ///
    /// This method is designed for environments where threading is not available,
    /// such as WebAssembly. It performs static analysis on a single file by:
    /// 1. Parsing the file
    /// 2. Resolving names
    /// 3. Scanning symbols and extending the provided codebase
    /// 4. Populating the codebase (resolving inheritance, traits, etc.)
    /// 5. Running the analyzer
    ///
    /// # Arguments
    ///
    /// * `file_id` - The ID of the file to analyze.
    ///
    /// # Returns
    ///
    /// An `IssueCollection` containing all issues found in the file.
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError`] when analysis or an external analyzer operation fails.
    pub fn oneshot(mut self, file_id: FileId) -> Result<IssueCollection, OrchestratorError> {
        let external_session = self.plugin_registry.create_external_analysis_session(self.database.files());
        let Ok(file) = self.database.get(&file_id) else {
            tracing::error!("File with ID {:?} not found in database", file_id);

            return Ok(IssueCollection::default());
        };

        let arena = LocalArena::new();

        let program = parse_file_borrowed_with_settings(&arena, &file, self.parser_settings);
        let resolved_names = NameResolver::new(&arena).resolve(program);

        let mut issues = IssueCollection::new();
        if program.has_errors() {
            for error in program.errors.iter() {
                issues.push(Issue::from(error));
            }
        }

        let semantics_checker = SemanticsChecker::new(self.settings.version);
        issues.extend(semantics_checker.check(&file, program, &resolved_names));

        let user_codebase = scan_program(&arena, &file, program, &resolved_names, self.settings.version);
        self.codebase.extend(user_codebase);
        let codebase_scan = self
            .plugin_registry
            .external_codebase_scan_plan()
            .map_err(AnalysisError::from)?
            .map(|plan| plan.capture(&file, program, &resolved_names))
            .transpose()
            .map_err(AnalysisError::from)?
            .flatten();

        populate_codebase(&mut self.codebase, &mut self.symbol_references, WordSet::default(), HashSet::default());

        self.plugin_registry.prepare_external_analyzer().map_err(AnalysisError::from)?;
        self.plugin_registry
            .run_external_codebase_scan(codebase_scan.into_iter().collect())
            .map_err(AnalysisError::from)?;

        let before = self
            .plugin_registry
            .run_external_before_analysis_hooks(
                &self.codebase,
                external_session.as_ref(),
                self.settings.find_unused_definitions,
            )
            .map_err(AnalysisError::from)?;
        issues.extend(before.issues);
        let additional_symbol_references = before.references;
        if !additional_symbol_references.is_empty() {
            self.symbol_references.extend(additional_symbol_references.clone());
        }

        let after_file = self.plugin_registry.has_external_after_file_analysis_hooks().map_err(AnalysisError::from)?;
        let after_analysis = self.plugin_registry.has_external_after_analysis_hooks().map_err(AnalysisError::from)?;
        let node_analysis_requirements =
            self.plugin_registry.external_node_analysis_requirements().map_err(AnalysisError::from)?;

        // Run the analyzer
        let mut analysis_result = AnalysisResult::new(self.symbol_references);
        let mut analyzer =
            Analyzer::new(&arena, &file, &resolved_names, &self.codebase, &self.plugin_registry, self.settings);
        if let Some(requirements) = node_analysis_requirements.as_ref() {
            analyzer = analyzer.with_node_analysis_requirements(requirements);
        }
        if after_file || after_analysis {
            analyzer = analyzer.with_deferred_pragmas();
        }
        if let Some(session) = external_session.as_ref() {
            analyzer = analyzer.with_external_analysis_session(session);
        }
        if !additional_symbol_references.is_empty() {
            analyzer = analyzer.with_additional_symbol_references(&additional_symbol_references);
        }

        let artifacts = analyzer.analyze_with_artifacts(program, &mut analysis_result)?;

        if after_file {
            let reported = self.plugin_registry.run_external_after_file_analysis_hooks(
                &file,
                program,
                &resolved_names,
                &artifacts,
                &self.codebase,
                external_session.as_ref(),
            )?;
            analysis_result.issues.extend(reported.issues);
            let has_late_references = !reported.references_by_file.is_empty();
            for references in reported.references_by_file.into_values() {
                analysis_result.symbol_references.extend(references);
            }

            if has_late_references {
                analysis_result.issues =
                    LateSymbolReferenceIssueReconciler::new(&self.codebase, &analysis_result.symbol_references)
                        .reconcile(std::mem::take(&mut analysis_result.issues));
            }
        }

        let mut pragma_reconciler =
            DeferredIssueReconciler::new(analysis_result.take_deferred_pragmas(), self.database.files());
        analysis_result.issues = pragma_reconciler.reconcile(std::mem::take(&mut analysis_result.issues))?;
        issues.extend(analysis_result.issues.iter().cloned());
        issues.extend(self.codebase.take_issues(true));
        if after_analysis {
            let snapshot = Arc::new(FileAnalysisSnapshot::new(
                &file,
                program,
                &resolved_names,
                &artifacts,
                &self.codebase,
                node_analysis_requirements.as_ref(),
            )?);
            let mut project_result = AnalysisResult::new(analysis_result.symbol_references);
            project_result.issues = issues.clone();
            let reported = self.plugin_registry.run_external_after_analysis_hooks(
                &project_result,
                &[snapshot],
                &self.codebase,
                external_session.as_ref(),
            )?;
            issues.extend(pragma_reconciler.reconcile(reported)?);
        }

        issues.extend(pragma_reconciler.finish()?);

        Ok(issues)
    }

    /// Runs the full analysis pipeline.
    ///
    /// This method scans all source files, builds the codebase, and runs the analyzer.
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError`] when scanning, codebase population, or per-file analysis fails.
    pub fn run(self) -> Result<AnalysisResult, OrchestratorError> {
        self.run_inner(true)
    }

    /// Runs analysis and returns issues, releasing project references when plugins do not need them.
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError`] when scanning, codebase population, or per-file analysis fails.
    pub fn run_issues(self) -> Result<IssueCollection, OrchestratorError> {
        self.run_inner(false).map(|result| result.issues)
    }

    fn run_inner(self, retain_project_references: bool) -> Result<AnalysisResult, OrchestratorError> {
        const ANALYSIS_PROGRESS_PREFIX: &str = "🔬 Analyzing";

        #[cfg(not(target_arch = "wasm32"))]
        let analysis_duration_threshold =
            Duration::from_millis(u64::from(self.settings.slow_file_warning_threshold_ms));
        let external_session =
            self.plugin_registry.create_external_analysis_session(self.database.files()).map(Arc::new);
        let retain_project_references =
            retain_project_references || self.plugin_registry.has_custom_plugins() || external_session.is_some();
        let codebase_scan_plan =
            self.plugin_registry.external_codebase_scan_plan().map_err(AnalysisError::from)?.map(Arc::new);
        let parser_settings = ParserSettings {
            elide_detached_whitespace: !self.plugin_registry.has_custom_plugins()
                && external_session.is_none()
                && codebase_scan_plan.is_none(),
            ..self.parser_settings
        };
        let lifecycle_capabilities = Arc::new(OnceLock::new());
        let additional_symbol_references = Arc::new(OnceLock::new());
        let reducer = AnalysisResultReducer {
            plugin_registry: Arc::clone(&self.plugin_registry),
            external_session: external_session.clone(),
            files: if external_session.is_some() {
                self.database.files().collect::<Vec<_>>().into()
            } else {
                Arc::from([])
            },
        };

        let pipeline = ParallelPipeline::new(
            ANALYSIS_PROGRESS_PREFIX,
            self.database,
            self.codebase,
            self.symbol_references,
            (self.settings.clone(), parser_settings),
            parser_settings,
            self.settings.version,
            Box::new(reducer),
            self.use_progress_bars,
        )
        // We only need file signatures if there's a custom plugin that can inspect them,
        // so just don't bother computing them here
        .with_file_signatures(self.plugin_registry.has_custom_plugins())
        .with_project_references(retain_project_references);

        let plugin_registry = Arc::clone(&self.plugin_registry);
        let before_plugin_registry = self.plugin_registry;
        let before_external_session = external_session.clone();
        let resolve_entry_points = self.settings.find_unused_definitions;
        let before_capabilities = Arc::clone(&lifecycle_capabilities);
        let map_capabilities = lifecycle_capabilities;
        let ignore_set = self.ignore_set;
        let before_additional_symbol_references = Arc::clone(&additional_symbol_references);
        let map_additional_symbol_references = additional_symbol_references;

        #[cfg(not(target_arch = "wasm32"))]
        let trace_enabled = tracing::enabled!(tracing::Level::TRACE);
        #[cfg(not(target_arch = "wasm32"))]
        let telemetry = Arc::new(AnalysisPhaseTelemetry::default());
        #[cfg(not(target_arch = "wasm32"))]
        let telemetry_for_closure = Arc::clone(&telemetry);

        let result = pipeline.run(
            move |file, program, resolved_names| {
                codebase_scan_plan
                    .as_deref()
                    .map(|plan| plan.capture(file, program, resolved_names))
                    .transpose()
                    .map(Option::flatten)
                    .map_err(AnalysisError::from)
                    .map_err(OrchestratorError::from)
            },
            move |codebase, symbol_references, codebase_scan_files| {
                before_plugin_registry.prepare_external_analyzer().map_err(AnalysisError::from)?;
                before_plugin_registry.run_external_codebase_scan(codebase_scan_files).map_err(AnalysisError::from)?;
                let capabilities = (
                    before_plugin_registry.has_external_after_file_analysis_hooks().map_err(AnalysisError::from)?,
                    before_plugin_registry.has_external_after_analysis_hooks().map_err(AnalysisError::from)?,
                    before_plugin_registry.external_node_analysis_requirements().map_err(AnalysisError::from)?,
                );

                let _result = before_capabilities.set(capabilities);
                #[cfg(not(target_arch = "wasm32"))]
                let lifecycle_start = trace_enabled.then(Instant::now);
                let before = before_plugin_registry
                    .run_external_before_analysis_hooks(
                        codebase,
                        before_external_session.as_deref(),
                        resolve_entry_points,
                    )
                    .map_err(AnalysisError::from)?;
                if !before.references.is_empty() {
                    symbol_references.extend(before.references.clone());
                    let _result = before_additional_symbol_references.set(Arc::new(before.references));
                }
                if !retain_project_references {
                    *symbol_references = SymbolReferences::new();
                }
                let issues = before.issues;

                #[cfg(not(target_arch = "wasm32"))]
                if let Some(start) = lifecycle_start {
                    tracing::trace!(
                        issues = issues.len(),
                        elapsed = ?start.elapsed(),
                        "External before-analysis hooks completed."
                    );
                }

                if issues.is_empty() {
                    Ok(None)
                } else {
                    let mut result = AnalysisResult::new(SymbolReferences::new());
                    result.issues = issues;
                    Ok(Some(AnalysisTaskResult { result, snapshot: None }))
                }
            },
            move |(settings, parser_settings), arena, source_file, codebase| {
                let (after_file, after_analysis, node_analysis_requirements) =
                    map_capabilities.get().cloned().unwrap_or_default();

                #[cfg(not(target_arch = "wasm32"))]
                let per_file_start = trace_enabled.then(Instant::now);
                let mut analysis_result = AnalysisResult::new(SymbolReferences::new());

                #[cfg(not(target_arch = "wasm32"))]
                let parse_start = trace_enabled.then(Instant::now);
                let program = parse_file_borrowed_with_settings(arena, &source_file, parser_settings);
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(start) = parse_start {
                    telemetry_for_closure.parse_ns.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                }

                #[cfg(not(target_arch = "wasm32"))]
                let resolve_start = trace_enabled.then(Instant::now);
                let resolved_names = NameResolver::new(arena).resolve(program);
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(start) = resolve_start {
                    telemetry_for_closure.resolve_ns.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                }

                if program.has_errors() {
                    analysis_result.issues.extend(program.errors.iter().map(Issue::from));
                }

                let semantics_checker = SemanticsChecker::new(settings.version);

                #[cfg(not(target_arch = "wasm32"))]
                let analyzer_new_start = trace_enabled.then(Instant::now);
                let mut analyzer =
                    Analyzer::new(arena, &source_file, &resolved_names, &codebase, &plugin_registry, settings);
                if let Some(requirements) = node_analysis_requirements.as_ref() {
                    analyzer = analyzer.with_node_analysis_requirements(requirements);
                }
                if after_file || after_analysis {
                    analyzer = analyzer.with_deferred_pragmas();
                } else {
                    analyzer = analyzer.with_ignore_set(&ignore_set);
                }
                if let Some(session) = external_session.as_deref() {
                    analyzer = analyzer.with_external_analysis_session(session);
                }
                if let Some(references) = map_additional_symbol_references.get() {
                    analyzer = analyzer.with_additional_symbol_references(references);
                }

                #[cfg(not(target_arch = "wasm32"))]
                if let Some(start) = analyzer_new_start {
                    telemetry_for_closure.analyzer_new_ns.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                }

                #[cfg(not(target_arch = "wasm32"))]
                let semantics_start = trace_enabled.then(Instant::now);
                analysis_result.issues.extend(semantics_checker.check(&source_file, program, &resolved_names));
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(start) = semantics_start {
                    telemetry_for_closure.semantics_ns.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                }

                #[cfg(not(target_arch = "wasm32"))]
                let analyze_start = trace_enabled.then(Instant::now);
                let artifacts = if after_file || after_analysis {
                    Some(analyzer.analyze_with_artifacts(program, &mut analysis_result)?)
                } else {
                    analyzer.analyze(program, &mut analysis_result)?;
                    None
                };
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(start) = analyze_start {
                    telemetry_for_closure.analyze_ns.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                }

                #[cfg(not(target_arch = "wasm32"))]
                if let Some(start) = per_file_start {
                    telemetry_for_closure.per_file_total_ns.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                    telemetry_for_closure.files.fetch_add(1, Relaxed);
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

                #[cfg(not(target_arch = "wasm32"))]
                let snapshot_start = (trace_enabled && (after_file || after_analysis)).then(Instant::now);
                let snapshot = if let Some(artifacts) = &artifacts {
                    Some(Arc::new(
                        FileAnalysisSnapshot::new(
                            &source_file,
                            program,
                            &resolved_names,
                            artifacts,
                            &codebase,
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
                    telemetry_for_closure.snapshot_ns.fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                    telemetry_for_closure.snapshots.fetch_add(1, Relaxed);
                }

                if !retain_project_references {
                    analysis_result.symbol_references = SymbolReferences::new();
                }
                if !after_file && !after_analysis {
                    analysis_result.issues.filter_out_ignored(&ignore_set, |file_id| {
                        (file_id == source_file.id).then(|| String::from_utf8_lossy(&source_file.name).into_owned())
                    });
                }
                Ok(AnalysisTaskResult { result: analysis_result, snapshot })
            },
        );

        #[cfg(not(target_arch = "wasm32"))]
        if trace_enabled {
            telemetry.dump();
            analyzer_telemetry::dump_and_reset();
        }

        result
    }
}

/// The "reduce" step for the analysis pipeline.
///
/// This struct aggregates the `AnalysisResult` from each parallel task into a single,
/// final `AnalysisResult` for the entire project.
#[derive(Debug)]
struct AnalysisTaskResult {
    result: AnalysisResult,
    snapshot: Option<Arc<FileAnalysisSnapshot>>,
}

#[derive(Debug, Clone)]
struct AnalysisResultReducer {
    plugin_registry: Arc<PluginRegistry>,
    external_session: Option<Arc<mago_analyzer::external::ExternalAnalysisSession>>,
    files: Arc<[Arc<File>]>,
}

impl Reducer<AnalysisTaskResult, AnalysisResult> for AnalysisResultReducer {
    fn reduce(
        &self,
        mut codebase: CodebaseMetadata,
        symbol_references: SymbolReferences,
        results: Vec<AnalysisTaskResult>,
    ) -> Result<AnalysisResult, OrchestratorError> {
        let mut aggregated_result = AnalysisResult::new(symbol_references);
        let mut issues = Vec::with_capacity(results.len() + 1);
        let mut snapshots = Vec::new();
        for mut result in results {
            issues.push(std::mem::take(&mut result.result.issues));
            aggregated_result.extend(result.result);
            snapshots.extend(result.snapshot);
        }

        issues.push(codebase.take_issues(true));
        aggregated_result.issues = IssueCollection::concat(issues);
        let after_file = self.plugin_registry.has_external_after_file_analysis_hooks().map_err(AnalysisError::from)?;
        if after_file {
            #[cfg(not(target_arch = "wasm32"))]
            let started_at = tracing::enabled!(tracing::Level::TRACE).then(Instant::now);
            let batches = snapshots
                .par_chunks(AFTER_FILE_ANALYSIS_BATCH_SIZE)
                .map(|files| {
                    self.plugin_registry.run_external_after_file_analysis_batch_hooks(
                        files,
                        &codebase,
                        self.external_session.as_deref(),
                    )
                })
                .collect::<Result<Vec<_>, _>>()
                .map_err(AnalysisError::from)?;
            #[cfg(not(target_arch = "wasm32"))]
            let issue_count = batches.iter().map(|batch| batch.issues.len()).sum::<usize>();
            let has_late_references = batches.iter().any(|batch| !batch.references_by_file.is_empty());
            for batch in batches {
                aggregated_result.issues.extend(batch.issues);
                for references in batch.references_by_file.into_values() {
                    aggregated_result.symbol_references.extend(references);
                }
            }

            if has_late_references {
                aggregated_result.issues =
                    LateSymbolReferenceIssueReconciler::new(&codebase, &aggregated_result.symbol_references)
                        .reconcile(std::mem::take(&mut aggregated_result.issues));
            }

            #[cfg(not(target_arch = "wasm32"))]
            if let Some(start) = started_at {
                tracing::trace!(
                    files = snapshots.len(),
                    batches = snapshots.len().div_ceil(AFTER_FILE_ANALYSIS_BATCH_SIZE),
                    issues = issue_count,
                    elapsed = ?start.elapsed(),
                    "External after-file hook batches completed."
                );
            }
        }

        let mut pragma_reconciler =
            DeferredIssueReconciler::new(aggregated_result.take_deferred_pragmas(), self.files.iter().cloned());
        aggregated_result.issues = pragma_reconciler.reconcile(std::mem::take(&mut aggregated_result.issues))?;
        let after_issues = self
            .plugin_registry
            .run_external_after_analysis_hooks(
                &aggregated_result,
                &snapshots,
                &codebase,
                self.external_session.as_deref(),
            )
            .map_err(AnalysisError::from)?;
        aggregated_result.issues.extend(pragma_reconciler.reconcile(after_issues)?);
        aggregated_result.issues.extend(pragma_reconciler.finish()?);

        #[cfg(not(target_arch = "wasm32"))]
        if codebase.class_likes.len() + codebase.function_likes.len() >= 4096 {
            let _ = std::thread::Builder::new().name("mago-drop".to_owned()).spawn(move || drop(codebase));
        }

        Ok(aggregated_result)
    }
}
