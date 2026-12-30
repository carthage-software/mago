use std::sync::Arc;

use foldhash::HashMap;
use foldhash::HashSet;
use mago_database::Database;
use mago_database::file::FileId;
use mago_reporting::Issue;

use crate::Server;
use crate::suppressions::Suppressions;

mod presentation;
mod sources;

pub use presentation::DiagnosticTags;
pub use presentation::code_spans;
pub use presentation::diagnostic_message;
pub use presentation::diagnostic_tags;
pub use presentation::message_lines;
pub use presentation::primary_annotation;
pub use presentation::related_annotations;
use sources::{CachedSource, Source, SourceKey};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct DiagnosticCache {
    sources: HashMap<SourceKey, CachedSource>,
}

/// Files without issues are included, so that the caller clears their old output.
pub struct DiagnosticUpdate {
    pub files: HashSet<FileId>,
    sources: Vec<(SourceKey, Source)>,
    unanalyzed: HashSet<FileId>,
}

impl DiagnosticCache {
    pub fn refresh(&mut self, server: &Server, changed: &[FileId]) -> DiagnosticUpdate {
        let sources = server
            .shared_analyzer_issues()
            .filter(|(_, _, issues)| !issues.is_empty())
            .map(|(file, codebase, issues)| (SourceKey::Analyzer(file, codebase), Source::Analyzer(Arc::clone(issues))))
            .chain(
                server
                    .lint_issue_sources()
                    .filter(|(_, analysis)| !analysis.lint_issues.is_empty())
                    .map(|(file, analysis)| (SourceKey::Linter(file), Source::Linter(Arc::clone(analysis)))),
            )
            .chain(
                server
                    .lint_issue_sources()
                    .filter(|(_, analysis)| !analysis.guard_issues.is_empty())
                    .map(|(file, analysis)| (SourceKey::Guard(file), Source::Guard(Arc::clone(analysis)))),
            );
        let files = self.update(sources, changed);
        let mut update = self.select(files);
        update.unanalyzed =
            update.files.iter().copied().filter(|file| server.excludes_analyzer_issues(*file)).collect();
        update
    }

    fn select(&self, files: HashSet<FileId>) -> DiagnosticUpdate {
        let mut sources: Vec<_> = self
            .sources
            .iter()
            .filter(|(_, source)| source.targets.iter().any(|target| files.contains(target)))
            .filter_map(|(key, source)| Some((*key, source.source.upgrade()?)))
            .collect();
        // Hash table growth must not change issue order.
        sources.sort_unstable_by_key(|(key, _)| *key);
        DiagnosticUpdate { files, sources, unanalyzed: HashSet::default() }
    }
}

impl DiagnosticUpdate {
    /// Apply analyzer ignores and baselines, and hide analyzer cascades while a file has parser errors.
    /// Linter issues keep their own rule settings and ignore policy.
    pub fn issues<'a>(
        &'a self,
        database: &'a Database<'_>,
        suppressions: &'a Suppressions,
    ) -> impl Iterator<Item = &'a Issue> {
        let visible = |key: SourceKey, issue: &Issue| {
            !matches!(key, SourceKey::Analyzer(..))
                || (!primary_annotation(issue).is_some_and(|primary| self.unanalyzed.contains(&primary.span.file_id))
                    && !suppressions.ignores(issue, database))
        };
        let baselines = suppressions.baselines();
        let parse_errors: HashSet<_> = self
            .sources
            .iter()
            .flat_map(|(key, source)| {
                source.issues().iter().filter(move |issue| is_parse_error(issue) && visible(*key, issue))
            })
            .filter_map(|issue| primary_annotation(issue).map(|primary| primary.span.file_id))
            .collect();
        self.sources
            .iter()
            .flat_map(|(key, source)| source.issues().iter().map(move |issue| (*key, issue)))
            .filter(move |(key, issue)| {
                primary_annotation(issue).is_some_and(|primary| {
                    self.files.contains(&primary.span.file_id)
                        && (!matches!(key, SourceKey::Analyzer(..))
                            || is_parse_error(issue)
                            || !parse_errors.contains(&primary.span.file_id))
                }) && visible(*key, issue)
                    && !baselines.list(key.tool(), issue, database)
            })
            .map(|(_, issue)| issue)
    }
}

fn is_parse_error(issue: &Issue) -> bool {
    matches!(issue.code.as_deref(), Some("parse" | "syntax"))
}
