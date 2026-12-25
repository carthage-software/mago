use std::collections::HashMap;

use serde_json::Value;
use serde_json::json;

use super::harness::Harness;

#[tokio::test]
async fn a_burst_of_opens_and_changes_ends_with_current_diagnostics() {
    const COUNT: usize = 60;
    let name = |index: usize| format!("f{index}.php");
    let source = |index: usize, function: &str| {
        let next = (index + 1) % COUNT;
        format!("<?php declare(strict_types=1);\nfunction {function}{index}(): int {{ return {function}{next}(); }}")
    };
    let files: Vec<_> = (0..COUNT).map(|index| (name(index), source(index, "old"))).collect();
    let files: Vec<_> = files.iter().map(|(name, source)| (name.as_str(), source.as_str())).collect();
    let mut h = Harness::start(&files).await;
    h.diagnostics().await;

    for index in 0..COUNT {
        h.open(&name(index), &source(index, "old")).await;
        h.change(&name(index), &source(index, "new"), 2).await;
    }
    // A malformed event must not keep the ones before it from being analyzed.
    h.notify("textDocument/didOpen", json!({ "textDocument": { "uri": h.url("bad.php") } })).await;
    let mut last: HashMap<String, Value> = HashMap::new();
    for published in h.diagnostics().await {
        last.insert(published["uri"].as_str().unwrap().to_owned(), published["diagnostics"].clone());
    }
    assert!(last.values().all(|issues| issues.as_array().unwrap().is_empty()), "{last:?}");
    let symbols = h.request("workspace/symbol", json!({ "query": "new59" })).await;
    assert_eq!(symbols.as_array().unwrap().len(), 1, "{symbols}");

    h.change(&name(0), &source(0, "gone"), 3).await;
    h.notify("textDocument/didOpen", json!({ "textDocument": { "uri": h.url("bad.php") } })).await;
    let issues = h.diagnostics().await;
    let broken = issues.iter().find(|published| published["uri"] == h.url(&name(COUNT - 1)));
    assert!(broken.is_some_and(|published| published["diagnostics"].to_string().contains("new0")), "{issues:?}");
}
