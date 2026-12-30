use super::document_path::DocumentPath;
use super::{OpenDocument, Workspace};
use foldhash::HashMap;
use std::cmp::Reverse;
use std::hash::Hash;
use std::path::{Path, PathBuf};

mod buffers;
mod disk;
mod file;
mod updates;

pub use updates::{WorkspaceChange, WorkspaceError, WorkspaceUpdate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileChange {
    Created,
    Changed,
    Deleted,
}

#[derive(Clone, Debug)]
pub struct FileEvent {
    pub path: PathBuf,
    pub kind: FileChange,
}

/// `K` identifies a caller's buffer and is never parsed. `W` may be a workspace or a caller's wrapper around one.
pub struct Workspaces<K = PathBuf, W = Workspace<K>> {
    entries: Vec<W>,
    documents: HashMap<K, OpenDocument>,
    held: Option<Vec<WorkspaceChange>>,
}

impl<K, W> Workspaces<K, W>
where
    K: Eq + Hash + Clone,
    W: AsRef<Workspace<K>> + AsMut<Workspace<K>>,
{
    #[must_use]
    pub fn new(mut workspaces: Vec<W>) -> Self {
        sort_by_root_len(&mut workspaces);
        Self { entries: workspaces, documents: HashMap::default(), held: None }
    }

    /// # Errors
    ///
    /// Returns an error if analysis fails after replaying the buffers.
    pub fn add(&mut self, mut entry: W) -> Result<usize, WorkspaceError> {
        let changed = self.refresh(entry.as_mut())?;
        self.entries.push(entry);
        self.arrange();
        Ok(changed)
    }

    /// Returns `None` when no workspace was loaded from that folder.
    ///
    /// # Errors
    ///
    /// Returns an error if analysis fails after replaying the buffers; the current workspace stays.
    pub fn replace(&mut self, mut entry: W) -> Result<Option<usize>, WorkspaceError> {
        let Some(index) = self.root_index(&entry.as_ref().folder) else {
            return Ok(None);
        };
        let changed = self.refresh(entry.as_mut())?;
        self.entries[index] = entry;
        self.arrange();
        Ok(Some(changed))
    }

    fn refresh(&self, workspace: &mut Workspace<K>) -> Result<usize, WorkspaceError> {
        let changed = self.replay_buffers(workspace);
        workspace
            .server
            .refresh_changed_files(&changed)
            .map_err(|cause| WorkspaceError { root: workspace.root.clone(), cause })?;
        Ok(changed.len())
    }

    fn arrange(&mut self) {
        sort_by_root_len(&mut self.entries);
        self.rebind_buffer_snapshots();
    }

    pub fn remove(&mut self, root: &Path) -> bool {
        let Some(index) = self.root_index(root) else {
            return false;
        };
        self.entries.remove(index);
        self.rebind_buffer_snapshots();
        true
    }

    #[must_use]
    pub fn contains_root(&self, root: &Path) -> bool {
        self.root_index(root).is_some()
    }

    fn root_index(&self, root: &Path) -> Option<usize> {
        self.entries
            .iter()
            .position(|ws| ws.as_ref().folder == root)
            .or_else(|| self.entries.iter().position(|ws| ws.as_ref().root == root))
    }

    pub fn for_path_mut(&mut self, path: &Path) -> Option<&mut W> {
        let index = self.owner_index(path)?;
        self.entries.get_mut(index)
    }

    #[must_use]
    pub fn owner_index(&self, path: &Path) -> Option<usize> {
        let path = DocumentPath::new(path);
        self.entries
            .iter()
            .position(|ws| path.requested().starts_with(&ws.as_ref().root))
            .or_else(|| self.entries.iter().position(|ws| ws.as_ref().builtin_file_at(path.requested()).is_some()))
            .or_else(|| self.entries.iter().position(|ws| path.resolved().starts_with(&ws.as_ref().root)))
            .or_else(|| {
                self.entries.iter().position(|ws| {
                    path.direct_file(ws.as_ref()).is_some() || ws.as_ref().matcher.contains(path.resolved())
                })
            })
            .or_else(|| self.entries.iter().position(|ws| path.file(ws.as_ref()).is_some()))
    }

    #[must_use]
    pub fn entries(&self) -> &[W] {
        &self.entries
    }
    pub fn entries_mut(&mut self) -> &mut [W] {
        &mut self.entries
    }
    #[must_use]
    pub fn documents(&self) -> &HashMap<K, OpenDocument> {
        &self.documents
    }
}

fn sort_by_root_len<K, W>(workspaces: &mut [W])
where
    W: AsRef<Workspace<K>>,
{
    workspaces.sort_by_key(|ws| Reverse(ws.as_ref().root.as_os_str().len()));
}

#[cfg(test)]
mod tests;
