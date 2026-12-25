use std::ops::Range;
use std::path::Path;
use std::path::PathBuf;
use std::process;

use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_syntax::parser::parse_file_borrowed_with_settings;
use serde_json::Value;
use serde_json::json;
use tempfile::TempDir;
use tower_lsp_server::gen_lsp_types::Position;
use tower_lsp_server::gen_lsp_types::TextEdit;
use tower_lsp_server::gen_lsp_types::Uri;

use crate::config::LoadOptions;
use crate::language_server::ServerConfig;
use crate::language_server::position::offset_at_position;
use crate::language_server::position::position_at_offset;
use crate::language_server::uri::UriFilePath;

use super::client::LspClient;

const BOOTSTRAP_TIMEOUT_SECS: u64 = 60;
const REQUEST_TIMEOUT_SECS: u64 = 10;

pub struct Harness {
    pub client: LspClient,
    pub workspace: PathBuf,
    pub server_capabilities: Value,
    version: i32,
    _dir: TempDir,
    _server: tokio::task::JoinHandle<()>,
    shutdown_tx: Option<tokio::sync::oneshot::Sender<()>>,
}

impl Harness {
    pub async fn start(files: &[(&str, &str)]) -> Self {
        Self::start_as(files, client_capabilities()).await
    }

    pub async fn start_as(files: &[(&str, &str)], capabilities: Value) -> Self {
        Self::start_with(files, ServerConfig::default(), capabilities).await
    }

    /// Start without the linter, so that only the analyzer reports issues.
    pub async fn start_analysis(files: &[(&str, &str)]) -> Self {
        let config = ServerConfig { linter: false, ..ServerConfig::default() };
        Self::start_with(files, config, client_capabilities()).await
    }

    /// Start in an existing directory, which the launch options name.
    pub async fn start_in(root: &Path, capabilities: Value) -> Self {
        let launch = LoadOptions { workspace: Some(root.to_path_buf()), ..LoadOptions::default() };
        let config = ServerConfig { linter: false, launch, ..ServerConfig::default() };
        Self::start_with(&[], config, capabilities).await
    }

    pub async fn start_markdown(files: &[(&str, &str)]) -> Self {
        Self::start_as(files, json!({ "textDocument": { "hover": { "contentFormat": ["markdown"] } } })).await
    }

    pub async fn start_with(files: &[(&str, &str)], config: ServerConfig, capabilities: Value) -> Self {
        Self::start_with_root(files, config, capabilities, None).await
    }

    /// `root` is what the client sends; the files always go to the temporary workspace.
    pub async fn start_with_root(
        files: &[(&str, &str)],
        config: ServerConfig,
        capabilities: Value,
        root: Option<&Path>,
    ) -> Self {
        let dir = tempfile::tempdir().unwrap();
        write_files(dir.path(), files);
        let root = url(root.unwrap_or(dir.path()));
        Self::boot(dir, config, json!({ "rootUri": root, "capabilities": capabilities })).await
    }

    pub async fn start_multi(folders: &[(&str, &[(&str, &str)])]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut entries = Vec::new();
        for (folder, files) in folders {
            write_files(&dir.path().join(folder), files);
            entries.push(json!({ "uri": url(&dir.path().join(folder)), "name": folder }));
        }
        let params = json!({ "workspaceFolders": entries, "capabilities": client_capabilities() });
        Self::boot(dir, ServerConfig::default(), params).await
    }

    async fn boot(dir: TempDir, config: ServerConfig, mut params: Value) -> Self {
        let (client_stream, server_stream) = tokio::io::duplex(256 * 1024);
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (read_half, write_half) = tokio::io::split(server_stream);
            tokio::select! {
                _ = crate::language_server::serve(read_half, write_half, config) => {}
                _ = shutdown_rx => {}
            }
        });

        let mut client = LspClient::new(client_stream);
        params["processId"] = json!(process::id());
        let init_id = client.send_request("initialize", params).await;
        let response = client.await_response(init_id, BOOTSTRAP_TIMEOUT_SECS).await;
        assert!(response.get("error").is_none(), "initialize failed: {response}");
        client.send_notification("initialized", json!({})).await;
        client.settle().await;

        Self {
            client,
            workspace: dir.path().to_path_buf(),
            server_capabilities: response["result"]["capabilities"].clone(),
            version: 1,
            _dir: dir,
            _server: server,
            shutdown_tx: Some(shutdown_tx),
        }
    }

    pub fn url(&self, name: &str) -> String {
        url(&self.workspace.canonicalize().unwrap().join(name))
    }

    pub async fn notify(&mut self, method: &str, params: Value) {
        self.client.send_notification(method, params).await;
    }

    pub async fn open(&mut self, name: &str, contents: &str) {
        self.open_uri(&self.url(name), contents, 1).await;
    }

    pub async fn open_uri(&mut self, uri: &str, contents: &str, version: i32) {
        let document = json!({ "uri": uri, "languageId": "php", "version": version, "text": contents });
        self.notify("textDocument/didOpen", json!({ "textDocument": document })).await;
    }

    pub async fn change(&mut self, name: &str, contents: &str, version: i32) {
        self.change_uri(&self.url(name), contents, version).await;
    }

    pub async fn change_uri(&mut self, uri: &str, contents: &str, version: i32) {
        let document = json!({ "uri": uri, "version": version });
        let params = json!({ "textDocument": document, "contentChanges": [{ "text": contents }] });
        self.notify("textDocument/didChange", params).await;
    }

    pub async fn edit(&mut self, name: &str, contents: &str) {
        self.version += 1;
        self.change(name, contents, self.version).await;
    }

    pub async fn save(&mut self, name: &str) {
        self.notify("textDocument/didSave", json!({ "textDocument": { "uri": self.url(name) } })).await;
    }

    pub async fn close(&mut self, name: &str) {
        self.close_uri(&self.url(name)).await;
    }

    pub async fn close_uri(&mut self, uri: &str) {
        self.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri } })).await;
    }

    pub async fn watched(&mut self, name: &str, kind: i32) {
        self.watched_uri(&self.url(name), kind).await;
    }

    pub async fn watched_uri(&mut self, uri: &str, kind: i32) {
        self.notify("workspace/didChangeWatchedFiles", json!({ "changes": [{ "uri": uri, "type": kind }] })).await;
    }

    pub fn write(&self, name: &str, contents: &str) {
        write_files(&self.workspace, &[(name, contents)]);
    }

    pub async fn request(&mut self, method: &str, params: Value) -> Value {
        self.try_request(method, params).await.unwrap_or_else(|error| panic!("{method} failed: {error}"))
    }

    pub async fn try_request(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let id = self.client.send_request(method, params).await;
        let mut response = self.client.await_response(id, REQUEST_TIMEOUT_SECS).await;
        if let Some(error) = response.get_mut("error") {
            return Err(error.take());
        }
        Ok(response.get_mut("result").unwrap_or_else(|| panic!("{method} returned no result")).take())
    }

    /// Wait until all earlier handlers' diagnostics reach the client.
    pub async fn diagnostics(&mut self) -> Vec<Value> {
        const MARKER: &str = "mago/testBarrier";
        self.client.send_notification(MARKER, json!({ "type": 4, "message": MARKER })).await;
        loop {
            let message = self.client.await_notification("window/logMessage").await;
            if message["params"]["message"] == MARKER {
                break;
            }
        }
        self.client
            .take_pending_notifications()
            .into_iter()
            .filter(|message| message["method"] == "textDocument/publishDiagnostics")
            .map(|message| message["params"].clone())
            .collect()
    }

    pub async fn at(&mut self, method: &str, name: &str, line: u32, character: u32) -> Value {
        let uri = self.url(name);
        self.at_uri(method, &uri, line, character).await
    }

    pub async fn at_offset(&mut self, method: &str, name: &str, source: &str, offset: usize) -> Value {
        let Position { line, character } = position(source, offset);
        self.at(method, name, line, character).await
    }

    /// The text of the hover at the first `marker` in `a.php`, empty when there is none.
    pub async fn hover_text(&mut self, source: &str, marker: &str) -> String {
        self.hover(source, marker).await["contents"]["value"].as_str().unwrap_or_default().to_owned()
    }

    pub async fn assert_hovers(&mut self, source: &str, cases: &[(&str, &str)]) {
        for (marker, expected) in cases {
            assert_eq!(self.hover_text(source, marker).await, *expected, "{marker}");
        }
    }

    pub async fn hover(&mut self, source: &str, marker: &str) -> Value {
        self.at_offset("textDocument/hover", "a.php", source, source.find(marker).unwrap()).await
    }

    pub async fn complete(&mut self, source: &str, offset: usize) -> Vec<Value> {
        let result = self.at_offset("textDocument/completion", "a.php", source, offset).await;
        result["items"].as_array().unwrap().clone()
    }

    /// Put `marked`, without its cursor, in the open `a.php` and complete there.
    pub async fn complete_marked(&mut self, marked: &str) -> (String, Vec<Value>) {
        let (source, offset) = cursor(marked);
        self.edit("a.php", &source).await;
        let items = self.complete(&source, offset).await;
        (source, items)
    }

    /// Request code actions for `range` of `a.php` whose title starts with `title`.
    pub async fn actions(&mut self, source: &str, range: Range<usize>, only: Value, title: &str) -> Vec<Value> {
        let mut context = json!({ "diagnostics": [] });
        if !only.is_null() {
            context["only"] = only;
        }
        let range = json!({ "start": position(source, range.start), "end": position(source, range.end) });
        let params = json!({ "textDocument": { "uri": self.url("a.php") }, "range": range, "context": context });
        let mut actions = self.request("textDocument/codeAction", params).await.as_array().cloned().unwrap_or_default();
        actions.retain(|action| action["title"].as_str().unwrap().starts_with(title));
        actions
    }

    pub async fn for_doc(&mut self, method: &str, name: &str) -> Value {
        let uri = self.url(name);
        self.request(method, json!({ "textDocument": { "uri": uri } })).await
    }

    pub fn url_in(&self, folder: &str, name: &str) -> String {
        url(&self.workspace.canonicalize().unwrap().join(folder).join(name))
    }

    pub async fn change_folders(&mut self, added: &[&Path], removed: &[&Path]) {
        let entries = |paths: &[&Path]| {
            paths.iter().map(|path| json!({ "uri": url(path), "name": "folder" })).collect::<Vec<_>>()
        };
        let event = json!({ "added": entries(added), "removed": entries(removed) });
        self.notify("workspace/didChangeWorkspaceFolders", json!({ "event": event })).await;
    }

    pub async fn add_folder(&mut self, folder: &str, files: &[(&str, &str)]) {
        let path = self.workspace.join(folder);
        write_files(&path, files);
        self.change_folders(&[&path], &[]).await;
    }

    pub async fn remove_folder(&mut self, folder: &str) {
        self.change_folders(&[], &[&self.workspace.join(folder)]).await;
    }

    pub async fn symbols(&mut self, query: &str) -> Vec<String> {
        let result = self.request("workspace/symbol", json!({ "query": query })).await;
        result.as_array().unwrap().iter().map(|symbol| symbol["name"].as_str().unwrap().to_owned()).collect()
    }

    pub async fn all_diagnostics(&mut self) -> Vec<Value> {
        let publications = self.diagnostics().await.into_iter();
        publications.flat_map(|publication| publication["diagnostics"].as_array().unwrap().clone()).collect()
    }

    pub async fn quick_fix(&mut self, diagnostic: &Value) -> Value {
        let context = json!({ "diagnostics": [diagnostic], "only": ["quickfix"] });
        let document = json!({ "uri": self.url("a.php") });
        let params = json!({ "textDocument": document, "range": diagnostic["range"], "context": context });
        let actions = self.request("textDocument/codeAction", params).await;
        let mut rows = actions.as_array().unwrap().iter();
        rows.find(|action| action["diagnostics"][0]["code"] == diagnostic["code"]).unwrap().clone()
    }

    pub async fn next_diagnostics(&mut self) -> Value {
        self.client.await_notification("textDocument/publishDiagnostics").await["params"].take()
    }

    pub async fn symbol(&mut self, name: &str) -> Value {
        self.for_doc("textDocument/documentSymbol", name).await[0]["name"].clone()
    }

    pub async fn at_uri(&mut self, method: &str, uri: &str, line: u32, character: u32) -> Value {
        let position = json!({ "line": line, "character": character });
        self.request(method, json!({ "textDocument": { "uri": uri }, "position": position })).await
    }
}

pub fn write_files(directory: &Path, files: &[(&str, &str)]) {
    std::fs::create_dir_all(directory).unwrap();
    for (name, contents) in files {
        let path = directory.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
}

pub fn file(source: &str) -> File {
    File::ephemeral(b"a.php".as_slice().into(), source.as_bytes().to_vec().into())
}

pub fn position(source: &str, offset: usize) -> Position {
    position_at_offset(&file(source), offset as u32)
}

/// Remove the last `|` or the first `<cursor>` from `marked` and return its offset.
pub fn cursor(marked: &str) -> (String, usize) {
    let (offset, marker) = match marked.find("<cursor>") {
        Some(offset) => (offset, "<cursor>"),
        None => (marked.rfind('|').unwrap(), "|"),
    };
    let mut source = marked.to_owned();
    source.replace_range(offset..offset + marker.len(), "");
    (source, offset)
}

pub fn labels(items: &[Value]) -> Vec<&str> {
    items.iter().map(|item| item["label"].as_str().unwrap()).collect()
}

pub fn has(items: &[Value], label: &str) -> bool {
    items.iter().any(|item| item["label"] == label)
}

pub fn any(rows: &Value, key: &str, value: impl Into<Value>) -> bool {
    let value = value.into();
    rows.as_array().is_some_and(|rows| rows.iter().any(|row| row[key] == value))
}

pub fn find<'a>(items: &'a [Value], label: &str) -> &'a Value {
    items.iter().find(|item| item["label"] == label).unwrap_or_else(|| panic!("missing {label}: {items:?}"))
}

pub fn apply(source: &str, item: &Value) -> String {
    let (file, edit) = (file(source), serde_json::from_value::<TextEdit>(item["textEdit"].clone()).unwrap());
    let range = offset_at_position(&file, edit.range.start)..offset_at_position(&file, edit.range.end);
    let mut result = source.to_owned();
    result.replace_range(range.start as usize..range.end as usize, &edit.new_text);
    result
}

/// The text of each parameter label of a signature, which the client gets as UTF-16 offsets.
pub fn parameter_labels(signature: &Value) -> Vec<String> {
    let label: Vec<_> = signature["label"].as_str().unwrap().encode_utf16().collect();
    let offset = |value: &Value| value.as_u64().unwrap() as usize;
    let parameters = signature["parameters"].as_array().unwrap().iter().map(|parameter| &parameter["label"]);
    parameters.map(|range| String::from_utf16(&label[offset(&range[0])..offset(&range[1])]).unwrap()).collect()
}

pub fn assert_valid_php(source: &str) {
    let arena = LocalArena::new();
    let file = file(source);
    let parsed = parse_file_borrowed_with_settings(&arena, &file, Default::default());
    assert!(!parsed.has_errors(), "{source}: {:?}", parsed.errors);
}

impl Drop for Harness {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

pub fn client_capabilities() -> Value {
    json!({ "textDocument": {
        "publishDiagnostics": { "relatedInformation": true, "codeDescriptionSupport": true, "tagSupport": { "valueSet": [1, 2] } },
        "codeAction": {
            "codeActionLiteralSupport": { "codeActionKind": { "valueSet": ["quickfix", "refactor"] } },
            "isPreferredSupport": true
        },
        "completion": { "completionItem": { "snippetSupport": true } },
        "rename": { "prepareSupport": true },
        "signatureHelp": { "signatureInformation": {
            "parameterInformation": { "labelOffsetSupport": true }, "activeParameterSupport": true
        } }
    } })
}

pub fn url(path: &Path) -> String {
    let Some(uri) = Uri::from_file_path(path) else {
        panic!("test workspace path is not absolute: {}", path.display());
    };

    uri.to_string()
}
