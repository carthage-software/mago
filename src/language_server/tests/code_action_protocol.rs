use mago_php_version::PHPVersion;
use serde_json::Value;
use serde_json::json;

use crate::config::language_server::Provider;
use crate::language_server::ServerConfig;

use super::harness::Harness;
use super::harness::client_capabilities;
use super::harness::position;
use super::references::apply;

const SOURCE: &str = "<?php new \\DateTime();";
const COMMAND: &str = "mago.applyCodeAction";

#[tokio::test]
async fn quick_fixes_attach_the_exact_published_preview() {
    let source = "<?php final class Holder { protected private(set) int $value = 1; } $number = (integer) 1;";
    for (markup, supports_links) in [(None, true), (Some(false), true), (Some(true), true), (Some(false), false)] {
        let mut capabilities = client_capabilities();
        capabilities["textDocument"]["publishDiagnostics"] = json!({
            "relatedInformation": true, "codeDescriptionSupport": supports_links, "tagSupport": {"valueSet": [1, 2]}
        });
        if let Some(markup) = markup {
            capabilities["textDocument"]["diagnostic"] = json!({"markupMessageSupport": markup});
        }
        let mut config = ServerConfig::default();
        config.configuration.php_version = PHPVersion::PHP85;
        config.configuration.linter.rules.no_protected_in_final.enabled = true;
        let mut h = Harness::start_with(&[("a.php", source)], config, capabilities).await;
        let published = h.all_diagnostics().await;
        for code in ["deprecated-cast", "no-protected-in-final"] {
            let diagnostic = published.iter().find(|diagnostic| diagnostic["code"] == code).unwrap();
            assert_eq!(h.quick_fix(diagnostic).await["diagnostics"], json!([diagnostic]));
            let is_markup = markup == Some(true);
            assert_eq!(diagnostic["message"]["kind"], if is_markup { json!("markdown") } else { Value::Null });
            if code == "no-protected-in-final" {
                assert!(!diagnostic["relatedInformation"].as_array().unwrap().is_empty(), "{diagnostic}");
                continue;
            }
            assert_eq!(diagnostic["codeDescription"].is_object(), supports_links);
            assert_eq!(diagnostic["tags"], json!([2]));
            if !is_markup && supports_links {
                let mut unsolicited = diagnostic.clone();
                unsolicited["message"] = json!({"kind": "markdown", "value": diagnostic["message"]});
                assert_eq!(h.quick_fix(&unsolicited).await["diagnostics"][0]["message"], diagnostic["message"]);
            }
        }
    }
}

#[tokio::test]
async fn code_action_context_rejects_malformed_markup_messages_without_stopping_the_session() {
    let mut capabilities = client_capabilities();
    capabilities["textDocument"]["diagnostic"] = json!({"markupMessageSupport": true});
    let mut h = Harness::start_as(&[("a.php", SOURCE)], capabilities).await;
    let range = json!({"start": {"line": 0, "character": 10}, "end": {"line": 0, "character": 10}});
    for message in [json!(false), json!({"value": "missing kind"}), json!({"kind": "markdown", "value": 123})] {
        let context = json!({"diagnostics": [{"range": range, "message": message}]});
        let params = json!({ "textDocument": {"uri": h.url("a.php")}, "range": range, "context": context });
        assert_eq!(h.try_request("textDocument/codeAction", params).await.unwrap_err()["code"], -32602);
        assert!(h.client.server_requests().is_empty());
    }
    assert_eq!(actions(&mut h, SOURCE, "\\DateTime", "refactor.rewrite").await.as_array().unwrap().len(), 1);
}

async fn actions(h: &mut Harness, source: &str, needle: &str, kind: &str) -> Value {
    let position = position(source, source.find(needle).unwrap());
    let context = json!({ "diagnostics": [], "only": [kind] });
    let range = json!({ "start": position, "end": position });
    let params = json!({ "textDocument": { "uri": h.url("a.php") }, "range": range, "context": context });
    h.request("textDocument/codeAction", params).await
}

async fn legacy(files: &[(&str, &str)]) -> Harness {
    Harness::start_as(files, json!({ "workspace": { "applyEdit": true } })).await
}

async fn command_arguments(h: &mut Harness) -> Value {
    actions(h, SOURCE, "\\DateTime", "refactor.rewrite").await[0]["arguments"].take()
}

/// The error code of a command that must fail before the client sees an edit.
async fn refused(h: &mut Harness, arguments: Value) -> Value {
    let params = json!({ "command": COMMAND, "arguments": arguments });
    let error = h.try_request("workspace/executeCommand", params).await.unwrap_err();
    assert!(h.client.server_requests().is_empty(), "a refused edit reached the client");
    error["code"].clone()
}

async fn execute(h: &mut Harness, arguments: &Value) -> i64 {
    let params = json!({ "command": COMMAND, "arguments": arguments });
    h.client.send_request("workspace/executeCommand", params).await
}

async fn apply_request(h: &mut Harness) -> Value {
    loop {
        let message = h.client.read_message(10).await;
        if message["method"] == "workspace/applyEdit" {
            assert!(message.get("id").is_some(), "{message}");
            return message;
        }
        assert!(message.get("id").is_none(), "expected workspace/applyEdit, got {message}");
    }
}

/// Turn the arguments of a command for one file into ones where `source` also edits `target`.
fn arguments(original: &Value, source: &str, target: &str) -> Value {
    let edits = &original[1]["changes"][original[0].as_str().unwrap()];
    let snapshot = |uri: &str| json!({ "uri": uri, "content_hash": original[2][0]["content_hash"] });
    let mut snapshots = vec![snapshot(source)];
    if source != target {
        snapshots.push(snapshot(target));
    }
    json!([source, { "changes": { (target): edits } }, snapshots])
}

#[tokio::test]
async fn code_action_advertisement_and_results_follow_client_support() {
    for capabilities in
        [json!({}), json!({ "workspace": { "applyEdit": false }, "textDocument": { "codeAction": {} } })]
    {
        let mut h = Harness::start_as(&[("a.php", SOURCE)], capabilities).await;
        assert!(h.server_capabilities["codeActionProvider"].is_null());
        assert!(h.server_capabilities["executeCommandProvider"].is_null());
        assert!(actions(&mut h, SOURCE, "\\DateTime", "refactor.rewrite").await.is_null());
    }

    let mut modern = Harness::start(&[("a.php", SOURCE)]).await;
    assert_eq!(
        modern.server_capabilities["codeActionProvider"]["codeActionKinds"],
        json!(["quickfix", "refactor.rewrite", "refactor.extract"])
    );
    assert!(modern.server_capabilities["executeCommandProvider"].is_null());
    let result = actions(&mut modern, SOURCE, "\\DateTime", "refactor.rewrite").await;
    assert_eq!(result.as_array().unwrap().len(), 1);
    assert_eq!(result[0]["kind"], "refactor.rewrite");
    assert!(result[0]["command"].is_null());
    assert_eq!(apply(SOURCE, &result[0]["edit"]["changes"][modern.url("a.php")]), "<?php new DateTime();");

    let mut legacy = self::legacy(&[("a.php", SOURCE)]).await;
    assert_eq!(legacy.server_capabilities["codeActionProvider"], true);
    assert_eq!(legacy.server_capabilities["executeCommandProvider"]["commands"], json!([COMMAND]));
    let commands = actions(&mut legacy, SOURCE, "\\DateTime", "refactor.rewrite").await;
    assert_eq!(commands.as_array().unwrap().len(), 1);
    assert_eq!(commands[0]["command"], COMMAND);
    assert_eq!(commands[0]["title"], result[0]["title"]);
    assert!(commands[0]["kind"].is_null());
    assert!(commands[0]["edit"].is_null());
    let arguments = &commands[0]["arguments"];
    assert_eq!(arguments.as_array().unwrap().len(), 3);
    assert_eq!(arguments[0], legacy.url("a.php"));
    assert_eq!(apply(SOURCE, &arguments[1]["changes"][legacy.url("a.php")]), "<?php new DateTime();");
    assert_eq!(arguments[2].as_array().unwrap().len(), 1);
    assert_eq!(arguments[2][0]["uri"], legacy.url("a.php"));
    let hash = arguments[2][0]["content_hash"].as_str().unwrap();
    assert!(hash.len() == 32 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()), "{hash}");
}

#[tokio::test]
async fn preferred_code_actions_require_client_support() {
    let source = "<?php function check(mixed $x): bool { return is_null($x); }";
    for preferred in [None, Some(false), Some(true)] {
        let capabilities = json!({ "textDocument": { "codeAction": {
            "codeActionLiteralSupport": { "codeActionKind": { "valueSet": [] } }, "isPreferredSupport": preferred
        } } });
        let mut config = ServerConfig::default();
        config.configuration.linter.rules.no_is_null.enabled = true;
        let mut h = Harness::start_with(&[("a.php", source)], config, capabilities).await;
        let result = actions(&mut h, source, "is_null", "quickfix").await;
        let mut rows = result.as_array().unwrap().iter();
        let action = rows.find(|action| action["diagnostics"][0]["code"] == "no-is-null").unwrap();
        assert_eq!(action["kind"], "quickfix");
        assert_eq!(action["isPreferred"], if preferred == Some(true) { json!(true) } else { Value::Null });
        assert_eq!(
            apply(source, &action["edit"]["changes"][h.url("a.php")]),
            "<?php function check(mixed $x): bool { return null === $x; }"
        );
    }
}

#[tokio::test]
async fn legacy_code_actions_apply_edits_while_document_changes_wait() {
    let mut h = legacy(&[("a.php", SOURCE)]).await;
    h.open("a.php", SOURCE).await;
    let arguments = command_arguments(&mut h).await;
    let id = execute(&mut h, &arguments).await;
    let request = apply_request(&mut h).await;
    assert_eq!(request["params"]["edit"], arguments[1]);
    let changed = apply(SOURCE, &request["params"]["edit"]["changes"][h.url("a.php")]);
    assert_eq!(changed, "<?php new DateTime();");
    h.change("a.php", &changed, 2).await;
    h.client.respond(request["id"].clone(), json!({ "applied": true })).await;
    assert_eq!(h.client.await_response(id, 10).await, json!({ "jsonrpc": "2.0", "id": id, "result": null }));
    assert_eq!(actions(&mut h, &changed, "DateTime", "refactor.rewrite").await, json!([]));
}

#[tokio::test]
async fn legacy_code_actions_report_client_refusals_and_errors() {
    let mut h = legacy(&[("a.php", SOURCE)]).await;
    let arguments = command_arguments(&mut h).await;
    let id = execute(&mut h, &arguments).await;
    let request = apply_request(&mut h).await;
    h.client.respond(request["id"].clone(), json!({ "applied": false, "failureReason": "Document changed" })).await;
    let error = json!({ "code": -32803, "message": "Document changed" });
    assert_eq!(h.client.await_response(id, 10).await["error"], error);

    let id = execute(&mut h, &arguments).await;
    let request = apply_request(&mut h).await;
    let error = json!({ "code": -32603, "message": "Edit failed" });
    h.client.respond_error(request["id"].clone(), error.clone()).await;
    assert_eq!(h.client.await_response(id, 10).await["error"], error);
}

#[tokio::test]
async fn code_action_commands_reject_bad_arguments_and_unknown_commands() {
    let mut h = legacy(&[("a.php", SOURCE)]).await;
    let arguments = command_arguments(&mut h).await;
    let (uri, edit, snapshots) = (&arguments[0], &arguments[1], &arguments[2]);
    for arguments in [
        Value::Null,
        json!([uri]),
        json!([uri, edit]),
        json!([false, edit]),
        json!([uri, { "changes": {} }, snapshots]),
        json!([uri, { "documentChanges": [] }, snapshots]),
        json!([uri, { "changes": edit["changes"], "changeAnnotations": {} }, snapshots]),
    ] {
        assert_eq!(refused(&mut h, arguments).await, -32602);
    }
    let params = json!({ "command": "mago.unknown", "arguments": arguments });
    assert_eq!(h.try_request("workspace/executeCommand", params).await.unwrap_err()["code"], -32602);
}

#[tokio::test]
async fn code_action_commands_obey_client_and_provider_settings() {
    let generated = command_arguments(&mut legacy(&[("a.php", SOURCE)]).await).await;
    let mut modern_with_apply = client_capabilities();
    modern_with_apply["workspace"] = json!({ "applyEdit": true });
    for (capabilities, disabled) in [
        (json!({}), false),
        (client_capabilities(), false),
        (modern_with_apply, false),
        (json!({ "workspace": { "applyEdit": true } }), true),
    ] {
        let mut config = ServerConfig::default();
        if disabled {
            config.configuration.language_server.disable.push(Provider::CodeAction);
        }
        let mut h = Harness::start_with(&[("a.php", SOURCE)], config, capabilities).await;
        assert!(!disabled || h.server_capabilities["codeActionProvider"].is_null());
        assert!(h.server_capabilities["executeCommandProvider"].is_null());
        let uri = h.url("a.php");
        refused(&mut h, arguments(&generated, &uri, &uri)).await;
    }
}

#[tokio::test]
async fn code_action_commands_check_source_and_target_workspaces() {
    let mut h = legacy(&[("a.php", SOURCE)]).await;
    let config = "[language-server]\ndisable = ['code-action']\n";
    h.add_folder("disabled", &[("a.php", SOURCE), ("mago.toml", config)]).await;
    let generated = command_arguments(&mut h).await;
    let (enabled, disabled, missing) = (h.url("a.php"), h.url("disabled/a.php"), h.url("missing.php"));
    let definition = h.at("textDocument/definition", "a.php", 0, 12).await;
    let builtin = definition["uri"].as_str().unwrap();
    for (source, target) in [
        (disabled.as_str(), enabled.as_str()),
        (&enabled, &disabled),
        (&enabled, &missing),
        (&enabled, builtin),
        (builtin, &enabled),
    ] {
        refused(&mut h, arguments(&generated, source, target)).await;
    }
}

#[tokio::test]
async fn legacy_code_actions_reject_changed_source_before_requesting_an_edit() {
    for open in [false, true] {
        let mut h = legacy(&[("a.php", SOURCE)]).await;
        if open {
            h.open("a.php", SOURCE).await;
        }
        let arguments = command_arguments(&mut h).await;
        let changed = "<?php /* edited */ new \\DateTime();";
        if open {
            h.change("a.php", changed, 2).await;
        } else {
            h.write("a.php", changed);
            h.watched("a.php", 2).await;
        }
        assert_eq!(refused(&mut h, arguments).await, -32801);
    }
}

#[tokio::test]
async fn legacy_code_actions_validate_source_and_other_edit_targets() {
    for changed in [None, Some("a.php"), Some("b.php")] {
        let mut h = legacy(&[("a.php", SOURCE), ("b.php", SOURCE)]).await;
        let arguments = arguments(&command_arguments(&mut h).await, &h.url("a.php"), &h.url("b.php"));
        for missing in 0..2 {
            let mut arguments = arguments.clone();
            arguments[2].as_array_mut().unwrap().remove(missing);
            assert_eq!(refused(&mut h, arguments).await, -32602);
        }
        if let Some(name) = changed {
            h.write(name, "<?php /* edited */ new \\DateTime();");
            h.watched(name, 2).await;
            assert_eq!(refused(&mut h, arguments).await, -32801);
            continue;
        }
        let id = execute(&mut h, &arguments).await;
        let request = apply_request(&mut h).await;
        assert_eq!(request["params"]["edit"], arguments[1]);
        h.client.respond(request["id"].clone(), json!({ "applied": true })).await;
        assert!(h.client.await_response(id, 10).await.get("error").is_none());
    }
}
