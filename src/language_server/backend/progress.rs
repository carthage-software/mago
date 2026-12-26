use tokio::sync::watch;
use tower_lsp_server::Client;
use tower_lsp_server::gen_lsp_types::ProgressToken;

/// Steps go out on a task of their own, so a client that answers late or never does not hold up the load.
/// The progress ends when this drops.
pub(in crate::language_server) struct Progress(Option<watch::Sender<String>>);

impl Progress {
    pub(in crate::language_server) fn start(client: &Client, supported: bool) -> Self {
        if !supported {
            return Self(None);
        }
        let (steps, mut receiver) = watch::channel(String::new());
        let client = client.clone();
        tokio::spawn(async move {
            let token = ProgressToken::String(format!("mago/load/{}", client.next_request_id()));
            // Nothing to show if the load is over, or if the client declined.
            if client.create_work_done_progress(token.clone()).await.is_err() || receiver.has_changed().is_err() {
                return;
            }
            let step = receiver.borrow_and_update().clone();
            let progress = client.progress(token, "Mago").with_message(step).begin().await;
            while receiver.changed().await.is_ok() {
                let step = receiver.borrow_and_update().clone();
                progress.report(step).await;
            }
            progress.finish().await;
        });

        Self(Some(steps))
    }

    pub(in crate::language_server) fn report(&self, step: String) {
        if let Some(steps) = &self.0 {
            steps.send_replace(step);
        }
    }
}
