use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use mago_database::git::GitIgnores;

use crate::config::Configuration;

#[derive(Default)]
pub struct RestartTriggers {
    files: Vec<PathBuf>,
    paths: Vec<PathBuf>,
    git: Option<Arc<GitIgnores>>,
}

impl RestartTriggers {
    /// Without `git` rules, `uses_git` means a new repository at the root would add them.
    /// A `pinned` configuration comes from `--config`, so the project's own files do not count.
    pub fn new(
        root: &Path,
        configuration: &Configuration,
        git: Option<Arc<GitIgnores>>,
        uses_git: bool,
        pinned: bool,
    ) -> Self {
        let mut files: Vec<_> = if pinned {
            Vec::new()
        } else {
            Configuration::project_config_candidates(root).map(|(file, _)| file).collect()
        };
        files.extend(configuration.config_file.iter().chain(&configuration.config_layers).cloned());
        if uses_git && git.is_none() {
            files.push(root.join(".git"));
        }

        let baselines =
            [&configuration.analyzer.baseline, &configuration.linter.baseline, &configuration.guard.baseline];
        files.extend(baselines.into_iter().flatten().map(|path| canonical(path)));

        files.sort_unstable();
        files.dedup();
        let paths = configuration.language_server.restart_on.iter().map(|entry| canonical(&root.join(entry))).collect();

        Self { files, paths, git }
    }

    pub fn matches(&self, path: &Path) -> bool {
        self.files.iter().any(|file| file == path)
            || self.paths.iter().any(|trigger| path.starts_with(trigger))
            || self.git.as_ref().is_some_and(|git| git.depends_on(path))
    }

    pub fn watched_files(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.files.iter().cloned().chain(self.git.iter().flat_map(|git| git.sources_outside()))
    }

    pub fn watched_paths(&self) -> &[PathBuf] {
        &self.paths
    }
}

fn canonical(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
