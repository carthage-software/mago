use std::cell::OnceCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use foldhash::HashMap;
use mago_database::file::{File, FileId};
use mago_database::{Database, DatabaseReader};

use super::Workspace;
use super::paths::file_id_for;

pub struct DocumentPath<'a> {
    requested: &'a Path,
    resolved: OnceCell<PathBuf>,
}

impl<'a> DocumentPath<'a> {
    #[must_use]
    pub fn new(requested: &'a Path) -> Self {
        Self { requested, resolved: OnceCell::new() }
    }

    pub fn requested(&self) -> &Path {
        self.requested
    }

    pub fn resolved(&self) -> &Path {
        self.resolved.get_or_init(|| resolve_path(self.requested))
    }

    pub fn direct_file<K>(&self, workspace: &Workspace<K>) -> Option<Arc<File>> {
        let database = workspace.database();
        let direct = |path: &Path| {
            workspace
                .builtin_file_at(path)
                .or_else(|| database.get(&file_id_for(&workspace.root, path)).ok().filter(|file| file.path.is_some()))
                .or_else(|| database.get(&workspace.opened_file_at(path)?).ok())
        };
        if let Some(file) = direct(self.requested()) {
            return Some(file);
        }
        direct(self.resolved())
    }

    pub fn file<K>(&self, workspace: &Workspace<K>) -> Option<Arc<File>> {
        if let Some(file) = self.direct_file(workspace) {
            return Some(file);
        }
        let resolved = self.resolved();
        // Missing files cannot match another live symlink target. Avoid scanning on new buffers.
        if !resolved.exists() {
            return None;
        }
        workspace.loaded_files().find(workspace.database(), self)
    }
}

/// Loaded files that may resolve to another path. Resolving every loaded path reads the file system
/// for each one, but a path can only resolve to another file name if it is a symlink itself.
#[derive(Default)]
pub(super) struct LoadedFiles {
    /// Keyed in lowercase, since a file system may ignore case.
    by_name: HashMap<OsString, Vec<FileId>>,
    links: Vec<FileId>,
}

impl LoadedFiles {
    pub fn new(database: &Database<'_>) -> Self {
        let mut loaded = Self::default();
        for file in database.files() {
            let Some(path) = file.path.as_deref() else { continue };
            if let Some(name) = path.file_name() {
                loaded.by_name.entry(name.to_ascii_lowercase()).or_default().push(file.id);
            }
            if path.is_symlink() {
                loaded.links.push(file.id);
            }
        }
        loaded
    }

    /// Directory walks keep symlink paths. Check likely names before renamed links.
    pub fn find(&self, database: &Database<'_>, document: &DocumentPath<'_>) -> Option<Arc<File>> {
        let named = |path: &Path| {
            path.file_name().and_then(|name| self.by_name.get(&name.to_ascii_lowercase())).into_iter().flatten()
        };
        named(document.requested())
            .chain(named(document.resolved()))
            .chain(&self.links)
            .filter_map(|id| database.get(id).ok())
            .find(|file| file.path.as_deref().is_some_and(|path| resolve_path(path) == document.resolved()))
    }
}

fn resolve_path(path: &Path) -> PathBuf {
    resolve_path_with_limit(path, 32)
}

fn resolve_path_with_limit(path: &Path, remaining_links: usize) -> PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    if remaining_links == 0 {
        return path.to_path_buf();
    }
    for ancestor in path.ancestors() {
        if let Ok(target) = ancestor.read_link() {
            let target = if target.is_absolute() { target } else { ancestor.parent().unwrap_or(ancestor).join(target) };
            let target = resolve_path_with_limit(&target, remaining_links - 1);
            let suffix = path.strip_prefix(ancestor).unwrap_or(Path::new(""));
            return if suffix.as_os_str().is_empty() { target } else { target.join(suffix) };
        }
        if let Ok(canonical) = ancestor.canonicalize() {
            return canonical.join(path.strip_prefix(ancestor).unwrap_or(Path::new("")));
        }
    }
    path.to_path_buf()
}
