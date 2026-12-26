use std::sync::Arc;
use std::sync::Weak;

use foldhash::HashMap;
use mago_database::DatabaseReader;
use mago_database::file::File;
use mago_database::file::FileId;
use mago_database::file::FileType;
use mago_database::membership::PathExclusions;
use mago_linter::external::ExternalLintError;
use mago_syntax::settings::ParserSettings;
use rayon::prelude::*;

use super::FileAnalysis;
use crate::guard::GuardContext;
use crate::linter::LinterContext;

pub(crate) struct FileAnalyses {
    entries: HashMap<FileId, CachedAnalysis>,
    linter: LinterContext,
    guard: Option<GuardContext>,
    /// The analyzer reports syntax and semantic issues for the files it covers.
    /// The file pass owns those checks for the rest, even when lint rules are
    /// disabled, unless a file is excluded from both the analyzer and the linter.
    analyzer: bool,
    analyzer_excludes: PathExclusions,
}

struct CachedAnalysis {
    /// The database file it was built from. While this handle lives, a database
    /// update cannot edit that file in place, so a new contents always has a new address.
    source: Weak<File>,
    analysis: Arc<FileAnalysis>,
}

impl FileAnalyses {
    pub(crate) fn new(
        linter: LinterContext,
        guard: Option<GuardContext>,
        analyzer: bool,
        analyzer_excludes: PathExclusions,
    ) -> Self {
        Self { entries: HashMap::default(), linter, guard, analyzer, analyzer_excludes }
    }

    pub(crate) fn parser_settings(&self) -> ParserSettings {
        self.linter.parser_settings
    }

    /// Why the external rules stopped, once. They stay off.
    pub(crate) fn take_external_failure(&mut self) -> Option<ExternalLintError> {
        let error = self.linter.external_failure.take()?;
        self.linter.external = None;
        Some(error)
    }

    pub(crate) fn invalidate(&mut self, files: &[FileId]) {
        for file in files {
            self.entries.remove(file);
        }
    }

    /// Query paths accept any file type. Identity checks keep direct database
    /// updates from serving stale data, even before an explicit refresh.
    pub(crate) fn get_or_build(&mut self, file: &Arc<File>) -> Arc<FileAnalysis> {
        if let Some(cached) = self.entries.get(&file.id)
            && std::ptr::eq(cached.source.as_ptr(), Arc::as_ptr(file))
        {
            return Arc::clone(&cached.analysis);
        }

        let entry = self.build(file);
        let analysis = Arc::clone(&entry.analysis);
        self.entries.insert(file.id, entry);
        analysis
    }

    /// Query-only data stays lazy. Diagnostic providers need fresh host results
    /// before the caller publishes issues.
    pub(crate) fn refresh_diagnostics(&mut self, database: &impl DatabaseReader, files: &[FileId]) {
        if !self.reports_any() {
            return;
        }

        for &id in files {
            let Ok(file) = database.get(&id) else {
                self.entries.remove(&id);
                continue;
            };

            if file.file_type == FileType::Host && self.reports(&file) {
                let entry = self.build(&file);
                self.entries.insert(id, entry);
            }
        }
    }

    pub(crate) fn reports_any(&self) -> bool {
        self.linter.registry.is_some() || self.guard.is_some() || !self.analyzer || !self.analyzer_excludes.is_empty()
    }

    fn reports(&self, file: &File) -> bool {
        self.linter.registry_for(file).is_some() || self.guard_for(file).is_some() || self.with_semantics(file)
    }

    fn guard_for(&self, file: &File) -> Option<&GuardContext> {
        self.guard.as_ref().filter(|guard| guard.covers(file))
    }

    fn with_semantics(&self, file: &File) -> bool {
        let unanalyzed = self.analyzer_excludes.excludes_file(file);
        (!self.analyzer || unanalyzed) && !(unanalyzed && self.linter.excludes.excludes_file(file))
    }

    pub(crate) fn refresh_all(&mut self, database: &impl DatabaseReader) {
        let files: Vec<_> = database.files_with_type(FileType::Host).filter(|file| self.reports(file)).collect();
        let entries: Vec<_> = files.into_par_iter().map(|file| (file.id, self.build(&file))).collect();
        self.entries.extend(entries);
    }

    pub(crate) fn sources(&self) -> impl Iterator<Item = (FileId, &Arc<FileAnalysis>)> + '_ {
        self.entries.iter().map(|(&file, entry)| (file, &entry.analysis))
    }

    pub(crate) fn analyses(&self) -> impl Iterator<Item = &Arc<FileAnalysis>> + '_ {
        self.entries.values().map(|entry| &entry.analysis)
    }

    fn build(&self, file: &Arc<File>) -> CachedAnalysis {
        let analysis = super::build(file, &self.linter, self.guard_for(file), self.with_semantics(file));
        CachedAnalysis { source: Arc::downgrade(file), analysis: Arc::new(analysis) }
    }
}
