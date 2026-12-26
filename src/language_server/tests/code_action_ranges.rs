use serde_json::json;

use super::harness::Harness;
use super::references::apply;

#[tokio::test]
async fn code_action_ranges_clamp_columns_and_reject_broken_ranges() {
    let source = "<?php\nnew \\😀Thing\n();";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let mut actions = async |start: [u32; 2], end: [u32; 2]| {
        let point = |[line, character]: [u32; 2]| json!({ "line": line, "character": character });
        let params = json!({
            "textDocument": { "uri": h.url("a.php") }, "range": { "start": point(start), "end": point(end) },
            "context": { "diagnostics": [], "only": ["refactor.rewrite"] },
        });
        h.request("textDocument/codeAction", params).await.as_array().cloned().unwrap_or_default()
    };
    let exact = actions([1, 4], [1, 12]).await;
    assert_eq!(exact.len(), 1, "{exact:?}");
    assert_eq!(actions([1, 4], [1, 999]).await, exact);
    for (start, end) in [([1, 8], [1, 5]), ([1, 4], [99, 0]), ([1, 6], [1, 6]), ([1, 4], [1, 6])] {
        assert!(actions(start, end).await.is_empty(), "{start:?} to {end:?}");
    }
    let edits = exact[0]["edit"]["changes"].as_object().unwrap().values().next().unwrap();
    assert_eq!(apply(source, edits), "<?php\nnew 😀Thing\n();");
}
