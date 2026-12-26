use serde_json::json;

use super::harness::Harness;
use super::harness::cursor;
use super::harness::find;
use super::harness::parameter_labels;

#[tokio::test]
async fn diagnostic_markup_messages_require_explicit_diagnostic_support() {
    let source = "<?php declare(strict_types=1); function expectsInt(int $value): void {} expectsInt('wrong');";
    for support in [None, Some(false), Some(true)] {
        let mut capabilities = super::harness::client_capabilities();
        capabilities["textDocument"]["hover"] = json!({"contentFormat": ["markdown"]});
        if let Some(support) = support {
            capabilities["textDocument"]["diagnostic"] = json!({"markupMessageSupport": support});
        }
        let mut harness = Harness::start_as(&[("a.php", source)], capabilities).await;
        let diagnostics = harness.all_diagnostics().await;
        let diagnostic = diagnostics.iter().find(|diagnostic| diagnostic["code"] == "invalid-argument").unwrap();
        let message = &diagnostic["message"];
        if support == Some(true) {
            assert_eq!(message["kind"], "markdown", "{diagnostic}");
            let value = message["value"].as_str().unwrap();
            assert_eq!(value.matches("\n\n").count(), 1, "{diagnostic}");
            assert!(value.contains("\\\n\\= Help\\: "), "{diagnostic}");
        } else {
            let message = message.as_str().unwrap();
            assert!(!message.contains("\n\n"), "{diagnostic}");
            assert!(message.contains("\n = Help: "), "{diagnostic}");
        }
    }
}

#[tokio::test]
async fn completion_insertion_respects_snippet_support() {
    for supported in [false, true] {
        for (marked, label, plain, snippet) in [
            ("<?php strle|;", "strlen", "strlen", "strlen($1)"),
            ("<?php DateTimeImmutable::createFromF|;", "createFromFormat", "createFromFormat", "createFromFormat($1)"),
            (
                "<?php namespace Lib; function work() {} namespace App; wor|;",
                "work",
                "\\Lib\\work",
                "\\\\Lib\\\\work($1)",
            ),
            ("<?php strle|('x');", "strlen", "strlen", "strlen"),
        ] {
            let (source, offset) = cursor(marked);
            let snippets = json!({"textDocument": {"completion": {"completionItem": {"snippetSupport": true}}}});
            let capabilities = if supported { snippets } else { json!({}) };
            let items = Harness::start_as(&[("a.php", &source)], capabilities).await.complete(&source, offset).await;
            let item = find(&items, label);
            assert_eq!(item["textEdit"]["newText"], if supported { snippet } else { plain }, "{marked}: {item}");
            assert_eq!(item["insertTextFormat"] == 2, supported && snippet != plain, "{item}");
        }
    }
}

#[tokio::test]
async fn completion_snippet_indentation_matches_the_negotiated_mode() {
    let source = "<?php class A {\n\tpublic function \n}";
    for (modes, default, expected, as_is) in [
        (None, None, None, false),
        (None, Some(1), None, true),
        (None, Some(2), None, false),
        (Some(vec![2]), Some(2), Some(2), false),
        (Some(vec![1, 2]), Some(2), Some(2), false),
        (Some(vec![1, 2]), Some(1), Some(2), false),
        (Some(vec![1]), Some(1), Some(1), true),
    ] {
        let mut capabilities = json!({"textDocument": {"completion": {"completionItem": {"snippetSupport": true}}}});
        if let Some(modes) = modes {
            capabilities["textDocument"]["completion"]["completionItem"]["insertTextModeSupport"] =
                json!({"valueSet": modes});
        }
        if let Some(default) = default {
            capabilities["textDocument"]["completion"]["insertTextMode"] = json!(default);
        }
        let mut h = Harness::start_as(&[("a.php", source)], capabilities).await;
        let result = h.at("textDocument/completion", "a.php", 1, 17).await;
        let item = find(result["items"].as_array().unwrap(), "public function");
        assert_eq!(item["insertTextMode"], json!(expected));
        let indent = if as_is { "\t" } else { "" };
        assert_eq!(
            item["textEdit"]["newText"],
            format!("public function ${{1:name}}(${{2}}): ${{3:void}}\n{indent}{{\n{indent}    $0\n{indent}}}"),
        );
    }
}

#[tokio::test]
async fn signature_labels_respect_client_support() {
    let source = "<?php function café(string $名, int $count): void {} café('', 1);";
    let offset = source.rfind('1').unwrap();
    for supported in [false, true] {
        let capabilities = json!({"textDocument": {"signatureHelp": {"signatureInformation": {
            "parameterInformation": {"labelOffsetSupport": supported}, "activeParameterSupport": supported
        }}}});
        let mut h = Harness::start_as(&[("a.php", source)], capabilities).await;
        let result = h.at_offset("textDocument/signatureHelp", "a.php", source, offset).await;
        assert_eq!(result["activeParameter"], 1, "{result}");
        let signature = &result["signatures"][0];
        assert_eq!(signature["activeParameter"], if supported { json!(1) } else { json!(null) }, "{result}");
        if supported {
            assert_eq!(parameter_labels(signature), ["string $名", "int $count"]);
        } else {
            let labels = json!([{ "label": "string $名" }, { "label": "int $count" }]);
            assert_eq!(signature["parameters"], labels, "{result}");
        }
    }
}

#[tokio::test]
async fn rename_options_require_prepare_support() {
    for prepare in [None, Some(false), Some(true)] {
        let mut capabilities = json!({});
        if let Some(prepare) = prepare {
            capabilities = json!({ "textDocument": { "rename": { "prepareSupport": prepare } } });
        }
        let mut h = Harness::start_as(&[("a.php", "<?php $value = 1;")], capabilities).await;
        let expected = if prepare == Some(true) { json!({ "prepareProvider": true }) } else { json!(true) };
        assert_eq!(h.server_capabilities["renameProvider"], expected);
        let result = h.request("textDocument/rename", json!({
            "textDocument": { "uri": h.url("a.php") }, "position": { "line": 0, "character": 7 }, "newName": "item"
        })).await;
        assert_eq!(
            super::references::apply("<?php $value = 1;", &result["changes"][h.url("a.php")]),
            "<?php $item = 1;"
        );
    }
}
