use super::{Workspace, Workspaces};
use mago_database::file::FileId;
use mago_orchestrator::error::OrchestratorError;
use std::hash::Hash;
use std::path::PathBuf;

#[derive(Default)]
pub struct WorkspaceUpdate {
    pub changed_files: usize,
    pub queries_changed: bool,
    pub affected: Vec<WorkspaceChange>,
    pub errors: Vec<WorkspaceError>,
}

pub struct WorkspaceChange {
    pub index: usize,
    pub files: Vec<FileId>,
}

#[derive(Debug)]
pub struct WorkspaceError {
    pub root: PathBuf,
    pub cause: OrchestratorError,
}

impl std::fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.root.display(), self.cause)
    }
}

impl std::error::Error for WorkspaceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}

impl<K, W> Workspaces<K, W>
where
    K: Eq + Hash + Clone,
    W: AsRef<Workspace<K>> + AsMut<Workspace<K>>,
{
    /// Store file changes without analyzing them until [`Self::release_analysis`], so a run of
    /// changes shares one analysis. Held updates report nothing, and queries before the release
    /// see the old analysis.
    pub fn hold_analysis(&mut self) {
        self.held.get_or_insert_default();
    }

    pub fn release_analysis(&mut self) -> WorkspaceUpdate {
        let mut held = self.held.take().unwrap_or_default();
        held.sort_by_key(|change| change.index);
        held.dedup_by(|next, change| {
            let same = next.index == change.index;
            if same {
                change.files.append(&mut next.files);
            }
            same
        });
        for change in &mut held {
            change.files.sort_unstable();
            change.files.dedup();
        }
        self.refresh_changes(held)
    }

    #[must_use]
    pub fn has_deferred_project_hooks(&self) -> bool {
        self.entries.iter().any(|entry| entry.as_ref().server.has_deferred_project_hooks())
    }

    pub fn run_deferred_project_hooks(&mut self) -> WorkspaceUpdate {
        let mut update = WorkspaceUpdate::default();
        if self.held.is_some() {
            return update;
        }
        for (index, entry) in self.entries.iter_mut().enumerate() {
            let workspace = entry.as_mut();
            match workspace.server.run_deferred_project_hooks() {
                Ok(true) => update.affected.push(WorkspaceChange { index, files: Vec::new() }),
                Ok(false) => {}
                Err(cause) => update.errors.push(WorkspaceError { root: workspace.root.clone(), cause }),
            }
        }
        update
    }

    pub(super) fn refresh_changes(&mut self, changes: Vec<WorkspaceChange>) -> WorkspaceUpdate {
        if let Some(held) = &mut self.held {
            held.extend(changes);
            return WorkspaceUpdate::default();
        }
        let mut update = WorkspaceUpdate::default();
        for WorkspaceChange { index, files } in changes {
            let workspace = self.entries[index].as_mut();
            if files.is_empty() && workspace.server.is_initialized() {
                continue;
            }
            update.changed_files += files.len();
            update.queries_changed = true;
            if let Err(cause) = workspace.server.refresh_changed_files(&files) {
                update.errors.push(WorkspaceError { root: workspace.root.clone(), cause });
            }
            update.affected.push(WorkspaceChange { index, files });
        }
        update
    }
}
