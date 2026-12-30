use std::sync::Mutex;

use serde_json::Value;
use serde_json::json;
use tokio::sync::mpsc;
use tower_lsp_server::Client;
use tower_lsp_server::LanguageServer;
use tower_lsp_server::LspService;
use tower_lsp_server::Server;
use tower_lsp_server::gen_lsp_types::{InitializeParams, InitializeResult, InitializedParams};
use tower_lsp_server::jsonrpc::Result as JsonRpcResult;

use crate::language_server::backend::progress::Progress;

use super::client::LspClient;

/// Report each step the test sends, until the test hangs up.
struct Loader {
    client: Client,
    steps: Mutex<Option<mpsc::UnboundedReceiver<&'static str>>>,
}

impl LanguageServer for Loader {
    async fn initialize(&self, _: InitializeParams) -> JsonRpcResult<InitializeResult> {
        Ok(InitializeResult::default())
    }

    async fn initialized(&self, _: InitializedParams) {
        let mut steps = self.steps.lock().unwrap().take().unwrap();
        let progress = Progress::start(&self.client, true);
        while let Some(step) = steps.recv().await {
            progress.report(step.to_owned());
        }
        drop(progress);
        self.client.log_message(tower_lsp_server::gen_lsp_types::MessageType::Info, "loaded").await;
    }

    async fn shutdown(&self) -> JsonRpcResult<()> {
        Ok(())
    }
}

async fn start() -> (LspClient, mpsc::UnboundedSender<&'static str>, Value) {
    let (sender, steps) = mpsc::unbounded_channel();
    let (client_stream, server_stream) = tokio::io::duplex(4096);
    let (service, socket) = LspService::new(|client| Loader { client, steps: Mutex::new(Some(steps)) });
    tokio::spawn(async move {
        let (reader, writer) = tokio::io::split(server_stream);
        Server::new(reader, writer, socket).serve(service).await;
    });
    let mut client = LspClient::new(client_stream);
    let id = client.send_request("initialize", json!({ "capabilities": {} })).await;
    client.await_response(id, 10).await;
    sender.send("reading").unwrap();
    client.send_notification("initialized", json!({})).await;
    let request = client.read_message(10).await;
    assert_eq!(request["method"], "window/workDoneProgress/create", "{request}");
    (client, sender, request)
}

#[tokio::test]
async fn progress_shows_each_step_and_ends_with_the_load() {
    let (mut client, steps, request) = start().await;
    client.respond(request["id"].clone(), Value::Null).await;
    let mut next = async || {
        let progress = client.await_notification("$/progress").await["params"].take();
        assert_eq!(progress["token"], request["params"]["token"]);
        progress["value"].clone()
    };
    let begin = next().await;
    assert_eq!((&begin["kind"], &begin["title"]), (&json!("begin"), &json!("Mago")), "{begin}");
    assert_eq!(begin["message"], "reading");
    steps.send("analyzing").unwrap();
    let report = next().await;
    assert_eq!((&report["kind"], &report["message"]), (&json!("report"), &json!("analyzing")), "{report}");
    drop(steps);
    assert_eq!(next().await["kind"], "end");
}

#[tokio::test]
async fn progress_stays_hidden_when_the_client_declines_or_answers_after_the_load() {
    for declined in [false, true] {
        let (mut client, steps, request) = start().await;
        if declined {
            client.respond_error(request["id"].clone(), json!({ "code": -32601, "message": "unknown" })).await;
        }
        steps.send("analyzing").unwrap();
        drop(steps);
        assert_eq!(client.await_notification("window/logMessage").await["params"]["message"], "loaded");
        if !declined {
            client.respond(request["id"].clone(), Value::Null).await;
        }
        let id = client.send_request("shutdown", Value::Null).await;
        client.await_response(id, 10).await;
        assert!(client.take_pending_notifications().is_empty());
    }
}
