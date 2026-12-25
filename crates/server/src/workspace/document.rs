use std::path::PathBuf;
use std::sync::Arc;

use mago_database::file::File;

use super::document_path::DocumentPath;

pub struct OpenDocument {
    /// Keep the requested path so a deleted symlink target cannot lose the loaded ID.
    pub path: PathBuf,
    pub resolved_path: PathBuf,
    /// Share one database allocation. Only the contents apply to other workspaces;
    /// each workspace derives its own file ID, logical name, and source type.
    pub snapshot: Arc<File>,
    /// Last accepted version; older or repeated changes are ignored.
    pub version: i32,
}

impl OpenDocument {
    pub fn matches(&self, path: &DocumentPath<'_>) -> bool {
        // A link may have a new target since the document opened. Resolve only a path that can lead to
        // the same file name, since resolving every open document reads the file system for each one.
        let may_lead_to_name = || {
            let name = self.path.file_name();
            name == path.resolved().file_name() || name != self.resolved_path.file_name()
        };

        self.path == path.requested()
            || self.resolved_path == path.resolved()
            || may_lead_to_name() && DocumentPath::new(&self.path).resolved() == path.resolved()
    }
}
