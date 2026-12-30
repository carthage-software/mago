use crate::language_server::uri::UriFilePath;
use std::path::PathBuf;

use tower_lsp_server::gen_lsp_types::{InitializeParams, RootPath, WorkspaceFolders};

mod loading;
mod restart_triggers;

pub use loading::build_workspace;
pub use loading::rebuild_workspace;
pub use loading::workspace_providers;
pub use restart_triggers::RestartTriggers;

/// One root for each open project, in the order that the LSP specification prefers.
#[must_use]
pub fn workspace_roots(params: &InitializeParams) -> Vec<PathBuf> {
    if let Some(WorkspaceFolders::WorkspaceFolderList(folders)) =
        &params.workspace_folders_initialize_params.workspace_folders
        && !folders.is_empty()
    {
        let roots: Vec<PathBuf> = folders.iter().filter_map(|f| f.uri.to_file_path().map(|p| p.into_owned())).collect();
        if !roots.is_empty() {
            return roots;
        }
    }

    #[allow(deprecated)]
    if let Some(uri) = &params.root_uri
        && let Some(path) = uri.to_file_path()
    {
        return vec![path.into_owned()];
    }

    #[allow(deprecated)]
    if let Some(RootPath::String(root)) = &params.root_path {
        return vec![PathBuf::from(root)];
    }

    Vec::new()
}
