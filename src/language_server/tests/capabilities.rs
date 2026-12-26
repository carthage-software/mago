use serde_json::Value;
use serde_json::json;

use super::harness::Harness;
use super::harness::has;

#[tokio::test]
async fn use_statements_lead_to_the_imported_class() {
    let lib = "<?php\nnamespace Bar;\nclass G {}\n";
    let consumer = "<?php\nnamespace Foo;\nuse Bar\\G as Qux;\n$x = new Qux();\n";
    let mut h = Harness::start(&[("lib.php", lib), ("c.php", consumer)]).await;
    let definition = h.at("textDocument/definition", "c.php", 2, 8).await;
    assert_eq!(definition["uri"], h.url("lib.php"), "{definition}");
    let hover = h.at("textDocument/hover", "c.php", 2, 8).await;
    assert!(hover["contents"]["value"].as_str().unwrap().contains("class G"), "{hover}");

    let params = json!({
        "textDocument": { "uri": h.url("c.php") },
        "position": { "line": 3, "character": 10 },
        "context": { "includeDeclaration": true },
    });
    let references = h.request("textDocument/references", params).await;
    for name in ["lib.php", "c.php"] {
        assert!(references.as_array().unwrap().iter().any(|row| row["uri"] == h.url(name)), "{name}: {references}");
    }
}

#[tokio::test]
async fn completion_does_not_offer_anonymous_classes() {
    let source = "<?php\nclass Real {}\n$x = new class {};\n$y = new R\n";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let items = h.complete(source, source.len() - 1).await;
    assert!(has(&items, "Real"), "{items:?}");
    assert!(!items.iter().any(|item| item["label"].as_str().unwrap().starts_with('{')), "{items:?}");
}

#[tokio::test]
async fn multi_workspace_applies_per_folder_config() {
    async fn formatted(h: &mut Harness, folder: &str) -> Value {
        let uri = h.url_in(folder, "a.php");
        let params = json!({ "textDocument": { "uri": uri }, "options": { "tabSize": 4, "insertSpaces": true } });
        h.request("textDocument/formatting", params).await[0]["newText"].clone()
    }
    let messy = "<?php\n\nfunction demo(): void {\necho 1;\n}\n";
    let mut h = Harness::start_multi(&[
        ("tabs", &[("a.php", messy), ("mago.toml", "[formatter]\nuse-tabs = true\n")]),
        ("spaces", &[("a.php", messy)]),
    ])
    .await;
    assert!(formatted(&mut h, "tabs").await.as_str().unwrap().contains("\n\techo"));
    assert!(formatted(&mut h, "spaces").await.as_str().unwrap().contains("\n    echo"));
}
