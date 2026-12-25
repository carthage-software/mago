use serde_json::Value;
use serde_json::json;
use tokio::time::Duration;
use tokio::time::timeout;

use crate::language_server::ServerConfig;

use super::client::LspClient;
use super::harness::Harness;
use super::harness::has;
use super::harness::url;

const HOLDER: &str = "<?php\nclass Holder {\n    public int $value = 0;\n}\n";

#[tokio::test]
async fn close_restores_disk_content() {
    let mut h = Harness::start(&[("h.php", HOLDER)]).await;
    h.change("h.php", "<?php class Unopened {}", 1).await;
    assert_eq!(h.symbols("Holder").await, ["Holder"]);
    h.open("h.php", HOLDER).await;
    h.change("h.php", "<?php class Vault {}", 2).await;
    assert_eq!(h.symbols("Vault").await, ["Vault"]);
    assert!(h.symbols("Holder").await.is_empty());
    h.close("h.php").await;
    assert_eq!(h.symbols("Holder").await, ["Holder"]);
}

#[tokio::test]
async fn old_versions_cannot_overwrite_the_open_buffer() {
    let mut h = Harness::start(&[("h.php", HOLDER)]).await;
    h.open("h.php", HOLDER).await;
    h.change("h.php", "<?php class Newest {}", 3).await;
    h.change("h.php", "<?php class Older {}", 2).await;
    h.change("h.php", "<?php class Duplicate {}", 3).await;
    h.open("h.php", HOLDER).await;
    assert_eq!(h.symbols("").await, ["Newest"]);
}

#[tokio::test]
async fn new_files_survive_close_only_when_saved() {
    let mut h = Harness::start(&[("h.php", HOLDER)]).await;
    for saved in [false, true] {
        h.open("new.php", "<?php class Fresh {}").await;
        assert_eq!(h.symbols("Fresh").await, ["Fresh"]);
        if saved {
            h.write("new.php", "<?php class Fresh {}");
            h.watched("new.php", 1).await;
        }
        h.close("new.php").await;
        assert_eq!(h.symbols("Fresh").await.len(), usize::from(saved));
    }
}

#[tokio::test]
async fn disk_changes_do_not_replace_open_buffers() {
    let mut h = Harness::start(&[("h.php", HOLDER)]).await;
    h.open("h.php", "<?php class Unsaved {}").await;
    h.write("h.php", "<?php class Disk {}");
    h.watched("h.php", 2).await;
    assert_eq!(h.symbols("").await, ["Unsaved"]);
    std::fs::remove_file(h.workspace.join("h.php")).unwrap();
    h.watched("h.php", 3).await;
    assert_eq!(h.symbols("").await, ["Unsaved"]);
    h.close("h.php").await;
    assert!(h.symbols("").await.is_empty());
}

#[tokio::test]
async fn diagnostics_start_at_initialize_and_follow_buffer_versions() {
    let bad = "<?php\nmissing_function();\n";
    let mut h = Harness::start_analysis(&[("a.php", bad)]).await;
    h.for_doc("textDocument/foldingRange", "a.php").await;
    let initial = h.next_diagnostics().await;
    assert!(!initial["diagnostics"].as_array().unwrap().is_empty());
    assert!(initial["version"].is_null());

    h.open("a.php", bad).await;
    let opened = h.next_diagnostics().await;
    assert_eq!(opened["version"], 1);

    for version in [2, 3] {
        h.change("a.php", "<?php\n", version).await;
        let changed = h.next_diagnostics().await;
        assert_eq!(changed["version"], version);
        assert!(changed["diagnostics"].as_array().unwrap().is_empty());
    }
    h.change("a.php", bad, 2).await;
    let stale = h.diagnostics().await;
    assert!(stale.is_empty(), "{stale:?}");

    h.close("a.php").await;
    h.for_doc("textDocument/foldingRange", "a.php").await;
    let closed = h.next_diagnostics().await;
    assert!(closed["version"].is_null());
    assert!(!closed["diagnostics"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn closing_unchanged_or_deleted_buffers_releases_diagnostic_versions() {
    let clean = "<?php\n";
    let bad = "<?php\nmissing_function();\n";
    let mut h = Harness::start_analysis(&[("clean.php", clean), ("bad.php", bad), ("deleted.php", clean)]).await;
    h.diagnostics().await;

    for (name, contents, delete) in
        [("clean.php", clean, false), ("bad.php", bad, false), ("deleted.php", clean, true), ("new.php", clean, false)]
    {
        h.open(name, contents).await;
        let opened = h.diagnostics().await;
        assert_eq!(opened.len(), 1, "{name}: {opened:?}");
        assert_eq!(opened[0]["uri"], h.url(name));
        assert_eq!(opened[0]["version"], 1);

        if delete {
            std::fs::remove_file(h.workspace.join(name)).unwrap();
            h.watched(name, 3).await;
            assert!(h.diagnostics().await.is_empty());
        }
        h.close(name).await;
        let closed = h.diagnostics().await;
        assert_eq!(closed.len(), 1, "{name}: {closed:?}");
        assert_eq!(closed[0]["uri"], h.url(name));
        assert!(closed[0]["version"].is_null(), "{name}: {closed:?}");
        assert_eq!(closed[0]["diagnostics"], opened[0]["diagnostics"], "{name}: {closed:?}");

        h.close(name).await;
        assert!(h.diagnostics().await.is_empty());
    }
}

#[tokio::test]
async fn dependency_changes_refresh_member_completion() {
    let definitions = "<?php\nclass Before { public function before(): void {} }\nclass After { public function after(): void {} }\nfunction make(): Before { return new Before(); }\n";
    let caller = "<?php\n$value = make();\n$value->before();\n";
    let mut h = Harness::start(&[("definitions.php", definitions), ("caller.php", caller)]).await;
    h.open("definitions.php", definitions).await;

    let before = h.at("textDocument/completion", "caller.php", 2, 8).await["items"].take();
    assert!(has(before.as_array().unwrap(), "before"), "{before}");

    let updated = definitions
        .replace("function make(): Before { return new Before(); }", "function make(): After { return new After(); }");
    h.change("definitions.php", &updated, 2).await;
    let after = h.at("textDocument/completion", "caller.php", 2, 8).await["items"].take();
    let items = after.as_array().unwrap();
    assert!(has(items, "after") && !has(items, "before"), "{after}");
}

#[tokio::test]
async fn borrowed_diagnostics_keep_scoped_ignores_and_buffer_versions() {
    let bad = "<?php\nmissing_function();\n";
    let mut h = Harness::start_analysis(&[
        ("mago.toml", "[analyzer]\nignore = [{ code = \"non-existent-function\", in = [\"a.php\"] }]\n"),
        ("a.php", bad),
        ("b.php", bad),
    ])
    .await;
    let initial = h.next_diagnostics().await;
    assert_eq!(initial["uri"], h.url("b.php"));
    assert!(initial["diagnostics"].as_array().unwrap().iter().any(|issue| issue["code"] == "non-existent-function"));
    h.open("a.php", bad).await;
    let opened = h.next_diagnostics().await;
    assert_eq!(opened["uri"], h.url("a.php"));
    assert_eq!(opened["version"], 1);
    assert!(opened["diagnostics"].as_array().unwrap().is_empty());
    h.change("a.php", "<?php\n\nmissing_function();\n", 2).await;
    let changed = h.next_diagnostics().await;
    assert_eq!(changed["version"], 2);
    assert!(changed["diagnostics"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn watcher_batches_honor_exclusions_and_keep_the_latest_disk_state() {
    let config = "[source]\nexcludes = [\"ignored.php\"]\n";
    let mut h =
        Harness::start(&[("mago.toml", config), ("a.php", "<?php class Old {}"), ("b.php", "<?php class Removed {}")])
            .await;
    std::fs::remove_file(h.workspace.join("b.php")).unwrap();
    for (name, source) in [
        ("a.php", "<?php class Changed {}"),
        ("late.php", "<?php class Late {}"),
        ("ignored.php", "<?php class Ignored {}"),
        ("notes.txt", "<?php class NotPHP {}"),
    ] {
        h.write(name, source);
    }
    let changes = [("a.php", 2), ("b.php", 3), ("late.php", 1), ("ignored.php", 1), ("notes.txt", 1), ("a.php", 2)]
        .map(|(name, kind)| json!({ "uri": h.url(name), "type": kind }));
    h.notify("workspace/didChangeWatchedFiles", json!({ "changes": changes })).await;
    assert_eq!(h.symbols("").await, ["Changed", "Late"]);
}

#[tokio::test]
async fn shutdown_stops_watcher_registration_without_a_client_response() {
    let workspace = tempfile::tempdir().unwrap();
    let (client, server) = tokio::io::duplex(8192);
    let server = tokio::spawn(async move {
        let (reader, writer) = tokio::io::split(server);
        crate::language_server::serve(reader, writer, ServerConfig::default()).await
    });
    let mut client = LspClient::new(client);
    let capabilities = json!({ "workspace": { "didChangeWatchedFiles": { "dynamicRegistration": true } } });
    let params = json!({ "rootUri": url(workspace.path()), "capabilities": capabilities });
    let id = client.send_request("initialize", params).await;
    client.await_response(id, 60).await;
    client.send_notification("initialized", json!({})).await;
    let registration = loop {
        let message = client.read_message(5).await;
        if message["method"] == "client/registerCapability" {
            break message;
        }
    };
    let id = client.send_request("shutdown", Value::Null).await;
    assert_eq!(client.read_message(5).await, json!({ "jsonrpc": "2.0", "id": id, "result": null }));

    // A late failure must not wake a detached task and emit a log after shutdown.
    client.respond_error(registration["id"].clone(), json!({ "code": -32603, "message": "refused" })).await;
    assert!(timeout(Duration::from_millis(100), client.read_message(10)).await.is_err());
    client.send_notification("exit", Value::Null).await;
    assert!(timeout(Duration::from_secs(5), server).await.unwrap().unwrap().is_ok());
}
