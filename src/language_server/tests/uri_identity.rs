#![cfg(unix)]

use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;

use serde_json::Value;
use serde_json::json;
use tempfile::TempDir;
use tower_lsp_server::gen_lsp_types::Location;

use crate::language_server::uri::UriFilePath;

use super::harness::Harness;
use super::harness::any;
use super::harness::client_capabilities;
use super::harness::url;
use super::references::READ_ONLY_STUBS;
use super::references::refusable;

fn alias_to(path: &Path) -> (TempDir, PathBuf) {
    let alias = tempfile::tempdir().unwrap();
    let link = alias.path().join("source");
    symlink(path, &link).unwrap();
    (alias, link)
}

async fn outline(h: &mut Harness, uri: &str) -> Value {
    h.request("textDocument/documentSymbol", json!({ "textDocument": { "uri": uri } })).await
}

async fn open_physical_alias(disk: &str, buffer: &str) -> (Harness, TempDir, String) {
    let mut h = Harness::start_analysis(&[("a.php", "<?php")]).await;
    let external = tempfile::tempdir().unwrap();
    let physical = external.path().join("Original.php");
    std::fs::write(&physical, disk).unwrap();
    symlink(&physical, h.workspace.join("Alias.php")).unwrap();
    h.watched("Alias.php", 1).await;
    h.diagnostics().await;
    let uri = url(&physical.canonicalize().unwrap());
    h.open_uri(&uri, buffer, 7).await;
    // Accept the buffer before the caller changes the link on disk.
    outline(&mut h, &uri).await;
    (h, external, uri)
}

async fn repoint(h: &mut Harness, external: &TempDir, contents: &str) {
    let replacement = external.path().join("Replacement.php");
    std::fs::write(&replacement, contents).unwrap();
    std::fs::remove_file(h.workspace.join("Alias.php")).unwrap();
    symlink(replacement, h.workspace.join("Alias.php")).unwrap();
    h.watched("Alias.php", 2).await;
}

fn publishes(rows: &[Value], uri: &str, version: Value, issues: bool) -> bool {
    rows.iter().any(|row| {
        row["uri"] == uri && row["version"] == version && row["diagnostics"].as_array().unwrap().is_empty() != issues
    })
}

const CALLER: &str = "<?php external_value(null);";

/// Start with a caller of `external_value`, which only `vendor/{link}` declares, and return the caller's URI.
async fn start_linked(root: &Path, link: &str, target: &Path) -> (Harness, String) {
    std::fs::create_dir(root.join("vendor")).unwrap();
    symlink(target, root.join("vendor").join(link)).unwrap();
    std::fs::write(root.join("caller.php"), CALLER).unwrap();
    std::fs::write(root.join("mago.toml"), "[source]\npaths = ['caller.php']\nincludes = ['vendor']\n").unwrap();
    (Harness::start_in(root, client_capabilities()).await, url(&root.join("caller.php")))
}

fn external_value(type_name: &str) -> String {
    format!("<?php function external_value({type_name} $value): {type_name} {{ return $value; }}")
}

async fn assert_signature(h: &mut Harness, caller: &str, type_name: &str) {
    let result = h.at_uri("textDocument/signatureHelp", caller, 0, CALLER.find("null").unwrap() as u32).await;
    let expected = format!("function external_value({type_name} $value): {type_name}");
    assert_eq!(result["signatures"][0]["label"], expected, "{result}");
}

#[tokio::test]
async fn symlink_and_parent_segment_uris_find_the_loaded_source() {
    let mut h = Harness::start(&[("a.php", "<?php class Loaded {}")]).await;
    let root = h.workspace.canonicalize().unwrap();
    let (_alias, link) = alias_to(&root);
    std::fs::create_dir(root.join("child")).unwrap();
    for path in [link.join("a.php"), root.join("child/../a.php")] {
        let uri = url(&path);
        let result = outline(&mut h, &uri).await;
        assert_eq!(result[0]["name"], "Loaded", "uri={uri}: {result}");
    }
}

#[tokio::test]
async fn open_alias_updates_the_loaded_file_and_blocks_canonical_disk_events() {
    let mut h = Harness::start(&[("a.php", "<?php class Disk {}")]).await;
    let (_alias, link) = alias_to(&h.workspace.canonicalize().unwrap());
    let alias_uri = url(&link.join("a.php"));
    let canonical_uri = h.url("a.php");
    h.open_uri(&alias_uri, "<?php class Buffer {}", 4).await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "Buffer");
    assert!(h.symbols("Disk").await.is_empty());

    h.watched("a.php", 2).await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "Buffer");
    h.notify("textDocument/didSave", json!({ "textDocument": { "uri": alias_uri } })).await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "Buffer");

    h.close_uri(&alias_uri).await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "Disk");
    assert!(h.symbols("Buffer").await.is_empty());
}

#[tokio::test]
async fn missing_alias_buffer_uses_its_existing_parents_identity() {
    let mut h = Harness::start(&[("anchor.php", "<?php")]).await;
    let (_alias, link) = alias_to(&h.workspace.canonicalize().unwrap());
    let alias_uri = url(&link.join("new/deep/a.php"));
    let canonical_uri = h.url("new/deep/a.php");
    h.open_uri(&alias_uri, "<?php class Unsaved {}", 1).await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "Unsaved");
    assert!(!h.workspace.join("new").exists());

    h.close_uri(&alias_uri).await;
    assert!(outline(&mut h, &canonical_uri).await.is_null());
}

#[tokio::test]
async fn duplicate_uri_for_an_open_file_cannot_change_or_close_its_buffer() {
    let mut h = Harness::start(&[("a.php", "<?php class Disk {}")]).await;
    let canonical_uri = h.url("a.php");
    let alias_uri = format!("{}%61.php", canonical_uri.strip_suffix("a.php").unwrap());
    h.open("a.php", "<?php class First {}").await;
    h.open_uri(&alias_uri, "<?php class Rejected {}", 99).await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "First");

    h.change_uri(&alias_uri, "<?php class Wrong {}", 100).await;
    h.close_uri(&alias_uri).await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "First");
    h.change("a.php", "<?php class Latest {}", 2).await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "Latest");
    h.close("a.php").await;
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "Disk");
}

#[tokio::test]
async fn opening_an_alias_moves_diagnostics_to_the_open_uri_and_version() {
    let mut h = Harness::start_analysis(&[("a.php", "<?php missing_function();")]).await;
    let canonical_uri = h.url("a.php");
    assert!(publishes(&h.diagnostics().await, &canonical_uri, Value::Null, true));

    let (_alias, link) = alias_to(&h.workspace.canonicalize().unwrap());
    let alias_uri = url(&link.join("a.php"));
    h.open_uri(&alias_uri, "<?php", 3).await;
    let opened = h.diagnostics().await;
    assert!(publishes(&opened, &canonical_uri, Value::Null, false), "{opened:?}");
    assert!(publishes(&opened, &alias_uri, json!(3), false), "{opened:?}");

    h.close_uri(&alias_uri).await;
    let closed = h.diagnostics().await;
    assert!(publishes(&closed, &alias_uri, Value::Null, false), "{closed:?}");
    assert!(publishes(&closed, &canonical_uri, Value::Null, true), "{closed:?}");
}

#[tokio::test]
async fn builtin_cache_alias_keeps_navigation_and_edit_guards() {
    let mut h = Harness::start(&[("a.php", "<?php strlen('x');")]).await;
    let location: Location = serde_json::from_value(h.at("textDocument/definition", "a.php", 0, 8).await).unwrap();
    let path = location.uri.to_file_path().unwrap().into_owned();
    let (_alias, link) = alias_to(path.parent().unwrap());
    let alias_uri = url(&link.join(path.file_name().unwrap()));
    let params = json!({ "textDocument": { "uri": alias_uri }, "position": location.range.start });
    let hover = h.request("textDocument/hover", params.clone()).await;
    assert!(hover["contents"]["value"].as_str().is_some_and(|value| value.contains("function strlen(")), "{hover}");
    h.open_uri(&alias_uri, "<?php", 1).await;
    assert_eq!(h.request("textDocument/hover", params.clone()).await, hover);
    assert_eq!(refusable(&mut h, "textDocument/prepareRename", params).await, Err(READ_ONLY_STUBS.into()));
}

#[tokio::test]
async fn loaded_symlinks_accept_buffer_changes() {
    for (link, target) in [("package", ""), ("Alias.php", "Actual.php")] {
        let (workspace, dependency) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let physical = dependency.path().canonicalize().unwrap().join("Actual.php");
        std::fs::write(&physical, external_value("int")).unwrap();
        let root = workspace.path().canonicalize().unwrap();
        let (mut h, caller) = start_linked(&root, link, &dependency.path().join(target)).await;
        assert_signature(&mut h, &caller, "int").await;
        let definition = h.at_uri("textDocument/definition", &caller, 0, 10).await;
        for (uri, type_name) in [(definition["uri"].as_str().unwrap(), "string"), (&url(&physical), "bool")] {
            assert_eq!(outline(&mut h, uri).await[0]["name"], "external_value");
            h.open_uri(uri, &external_value(type_name), 1).await;
            assert_signature(&mut h, &caller, type_name).await;
            h.close_uri(uri).await;
            assert_signature(&mut h, &caller, "int").await;
        }
    }
}

#[tokio::test]
async fn open_renamed_link_keeps_its_buffer_after_the_target_is_deleted() {
    let (workspace, dependency) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let physical = dependency.path().canonicalize().unwrap().join("Actual.php");
    std::fs::write(&physical, external_value("int")).unwrap();
    let root = workspace.path().canonicalize().unwrap();
    let (mut h, caller) = start_linked(&root, "Alias.php", &physical).await;
    let alias_uri = url(&root.join("vendor/Alias.php"));
    h.open_uri(&alias_uri, &external_value("string"), 1).await;
    assert_signature(&mut h, &caller, "string").await;

    std::fs::remove_file(&physical).unwrap();
    h.change_uri(&alias_uri, &external_value("bool"), 2).await;
    assert_signature(&mut h, &caller, "bool").await;
    for uri in [&alias_uri, &url(&physical)] {
        h.watched_uri(uri, 3).await;
        assert_signature(&mut h, &caller, "bool").await;
    }
    h.close_uri(&alias_uri).await;
    assert!(h.symbols("external_value").await.is_empty());
}

#[tokio::test]
async fn physical_buffer_close_removes_a_deleted_loaded_alias() {
    let (mut h, external, physical_uri) =
        open_physical_alias("<?php class Original {}", "<?php class Unsaved {}").await;
    let alias_uri = h.url("Alias.php");
    std::fs::remove_file(h.workspace.join("Alias.php")).unwrap();
    h.watched("Alias.php", 3).await;
    assert_eq!(outline(&mut h, &alias_uri).await[0]["name"], "Unsaved");

    h.close_uri(&physical_uri).await;
    assert!(outline(&mut h, &alias_uri).await.is_null());
    assert!(external.path().join("Original.php").is_file());
    for name in ["Original", "Unsaved"] {
        assert!(h.symbols(name).await.is_empty());
    }
}

#[tokio::test]
async fn closing_a_buffer_under_a_replaced_directory_removes_its_symbols() {
    let mut h = Harness::start_analysis(&[("a.php", "<?php")]).await;
    let directory = h.workspace.join("src");
    std::fs::create_dir(&directory).unwrap();
    std::fs::write(directory.join("Model.php"), "<?php class Model {}").unwrap();
    h.watched("src", 1).await;
    h.open("src/Model.php", "<?php class UnsavedModel {}").await;
    let uri = h.url("src/Model.php");
    assert_eq!(outline(&mut h, &uri).await[0]["name"], "UnsavedModel");

    std::fs::remove_dir_all(&directory).unwrap();
    std::fs::write(&directory, "replacement file").unwrap();
    h.watched("src", 3).await;
    assert_eq!(outline(&mut h, &uri).await[0]["name"], "UnsavedModel");
    h.close("src/Model.php").await;
    assert!(outline(&mut h, &uri).await.is_null());
    assert!(h.symbols("UnsavedModel").await.is_empty());
}

#[tokio::test]
async fn physical_buffer_close_restores_each_workspaces_loaded_path() {
    let (mut h, external, physical_uri) =
        open_physical_alias("<?php class Original {}", "<?php class Unsaved {}").await;
    let alias_uri = h.url("Alias.php");
    h.change_folders(&[&external.path().canonicalize().unwrap()], &[]).await;
    assert_eq!(outline(&mut h, &physical_uri).await[0]["name"], "Unsaved");

    repoint(&mut h, &external, "<?php class Replacement {}").await;
    for uri in [&physical_uri, &alias_uri] {
        assert_eq!(outline(&mut h, uri).await[0]["name"], "Unsaved");
    }

    h.close_uri(&physical_uri).await;
    assert_eq!(outline(&mut h, &alias_uri).await[0]["name"], "Replacement");
    assert_eq!(outline(&mut h, &physical_uri).await[0]["name"], "Original");
}

#[tokio::test]
async fn physical_buffer_close_moves_unchanged_diagnostics_to_a_repointed_alias() {
    let source = "<?php missing_function();";
    let (mut h, external, physical_uri) = open_physical_alias(source, source).await;
    let alias_uri = h.url("Alias.php");
    let opened = h.diagnostics().await;
    let buffer = opened.iter().find(|message| message["uri"] == physical_uri).unwrap();
    assert_eq!(buffer["version"], 7);
    assert!(buffer["diagnostics"].as_array().unwrap().iter().any(|issue| issue["code"] == "non-existent-function"));

    repoint(&mut h, &external, source).await;
    assert!(h.diagnostics().await.is_empty());

    h.close_uri(&physical_uri).await;
    let closed = h.diagnostics().await;
    assert_eq!(closed.len(), 2, "{closed:?}");
    let cleared = closed.iter().find(|message| message["uri"] == physical_uri).unwrap();
    assert!(cleared["version"].is_null());
    assert_eq!(cleared["diagnostics"], json!([]));
    let restored = closed.iter().find(|message| message["uri"] == alias_uri).unwrap();
    assert!(restored["version"].is_null());
    assert_eq!(restored["diagnostics"], buffer["diagnostics"]);
}

#[tokio::test]
async fn closing_an_unreadable_alias_ends_its_diagnostic_uri_and_version() {
    let mut h = Harness::start_analysis(&[("a.php", "<?php")]).await;
    let canonical_uri = h.url("a.php");
    let (_alias, link) = alias_to(&h.workspace.canonicalize().unwrap());
    let alias_uri = url(&link.join("a.php"));
    h.diagnostics().await;
    h.open_uri(&alias_uri, "<?php class Retained {} missing_function();", 7).await;
    let opened = h.diagnostics().await;
    assert!(publishes(&opened, &alias_uri, json!(7), true), "{opened:?}");

    let path = h.workspace.join("a.php");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    h.close_uri(&alias_uri).await;
    let closed = h.diagnostics().await;
    assert!(publishes(&closed, &alias_uri, Value::Null, false), "{closed:?}");
    assert!(publishes(&closed, &canonical_uri, Value::Null, true), "{closed:?}");
    assert_eq!(outline(&mut h, &canonical_uri).await[0]["name"], "Retained");
}

#[tokio::test]
async fn open_uri_chooses_one_diagnostic_owner_across_loaded_aliases() {
    let source = "<?php missing_function();";
    let mut h = Harness::start_multi(&[(
        "long-root",
        &[("Actual.php", source), ("mago.toml", "[analyzer]\nignore = ['non-existent-function']\n")],
    )])
    .await;
    let alias_root = h.workspace.join("a");
    std::fs::create_dir(&alias_root).unwrap();
    symlink(h.workspace.join("long-root/Actual.php"), alias_root.join("Alias.php")).unwrap();
    h.add_folder("a", &[]).await;
    let alias_uri = h.url_in("a", "Alias.php");
    let physical_uri = h.url_in("long-root", "Actual.php");
    let initial = h.diagnostics().await;
    assert!(publishes(&initial, &alias_uri, Value::Null, true), "{initial:?}");

    h.open_uri(&physical_uri, source, 3).await;
    let opened = h.diagnostics().await;
    assert_eq!(opened.len(), 2, "{opened:?}");
    assert!(publishes(&opened, &alias_uri, Value::Null, false), "{opened:?}");
    let physical = opened.iter().find(|message| message["uri"] == physical_uri).unwrap();
    assert_eq!(physical["version"], 3, "{opened:?}");
    assert!(!any(&physical["diagnostics"], "code", "non-existent-function"), "{opened:?}");
    assert!(h.diagnostics().await.is_empty());
}
