use std::path::PathBuf;
use std::time::Instant;

use tower_lsp_server::gen_lsp_types::MessageType;

use crate::language_server::registry::{WorkspaceRegistry, WorkspaceUpdate};
use crate::language_server::workspace::build_workspace;

use super::Backend;
use super::progress::Progress;

impl Backend {
    pub(super) async fn load_workspaces(&self) {
        let Some(session) = self.session.get() else { return };
        let folders = session.take_folders();
        if folders.is_empty() {
            return;
        }

        let started = Instant::now();
        let progress = self.progress();
        let mut workspaces = Vec::new();
        for root in folders {
            tracing::info!(root = %root.display(), "bootstrap starting");
            let root_label = root.display().to_string();

            match build_workspace(root, &self.config, |step| progress.report(step)) {
                Ok(workspace) => workspaces.push(workspace),
                Err(err) => {
                    tracing::error!(root = %root_label, error = %err, "bootstrap failed");
                    self.client
                        .log_message(
                            MessageType::Error,
                            format!("mago-server: bootstrap failed for {root_label}: {err}"),
                        )
                        .await;
                }
            }
        }

        let count = workspaces.len();
        let warnings = session.with_registry_mut(|registry| {
            *registry = WorkspaceRegistry::new(workspaces);
            registry.take_warnings()
        });
        self.show_warnings(warnings).await;
        tracing::info!(elapsed = ?started.elapsed(), workspaces = count, "ready");
    }

    pub(super) fn progress(&self) -> Progress {
        Progress::start(&self.client, self.client_preferences().work_done_progress)
    }

    pub(super) async fn add_workspace_folder(&self, root: PathBuf) {
        let canonical = dunce::canonicalize(&root).unwrap_or_else(|_| root.clone());
        if self
            .with_registry(|registry| registry.contains_root(&root) || registry.contains_root(&canonical))
            .unwrap_or(true)
        {
            return;
        }

        let root_label = root.display().to_string();
        let progress = self.progress();

        match build_workspace(root, &self.config, |step| progress.report(step)) {
            Ok(workspace) => {
                self.apply_registry_update(move |registry| registry.add(workspace)).await;
            }
            Err(err) => {
                tracing::error!(root = %root_label, error = %err, "adding workspace folder failed");
            }
        }
    }

    pub(super) async fn remove_workspace_folder(&self, root: PathBuf) {
        if let Some(session) = self.session.get() {
            session.restarts.lock().unwrap().cancel(&root);
        }
        self.apply_registry_update(move |registry| {
            let refresh_code_lenses = registry.contains_root(&root);
            WorkspaceUpdate { diagnostics: registry.remove(&root), refresh_code_lenses, ..WorkspaceUpdate::default() }
        })
        .await;
    }
}
