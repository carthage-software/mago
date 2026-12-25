use serde_json::Value;
use serde_json::json;

use super::harness::Harness;
use super::harness::has;

const SOURCE: &str = "<?php
interface 😀Contract {}
class Item implements 😀Contract
{}
function 😀make(string $value, int $count = 1): void {}
😀make
('😀',
1);
$😀item = 1;
echo $😀item
;";

async fn query(h: &mut Harness, method: &str, line: u32, character: u32) -> Value {
    let params = json!({
        "textDocument": { "uri": h.url("a.php") }, "position": { "line": line, "character": character },
        "context": { "includeDeclaration": true, "triggerKind": 1, "isRetrigger": false }, "newName": "Renamed",
    });
    let result = h.request(&format!("textDocument/{method}"), params).await;
    if method == "completion" { result["items"].clone() } else { result }
}

fn has_result(value: &Value) -> bool {
    !value.is_null() && !value.as_array().is_some_and(Vec::is_empty)
}

/// Every request must clamp a column past the line's end, and decline a split character or a missing line.
#[tokio::test]
async fn positions_clamp_columns_and_reject_split_characters_and_missing_lines() {
    for newline in ["\n", "\r\n"] {
        let source = SOURCE.replace('\n', newline);
        let mut h = Harness::start(&[("a.php", &source)]).await;
        for (method, line, split) in [
            ("hover", 2, 23),
            ("definition", 2, 23),
            ("references", 2, 23),
            ("documentHighlight", 2, 23),
            ("typeDefinition", 2, 23),
            ("implementation", 2, 23),
            ("prepareTypeHierarchy", 2, 23),
            ("prepareRename", 2, 23),
            ("rename", 2, 23),
            ("rename", 9, 7),
            ("prepareCallHierarchy", 5, 1),
            ("completion", 5, 1),
            ("signatureHelp", 6, 3),
        ] {
            let end = source.lines().nth(line as usize).unwrap().encode_utf16().count() as u32;
            let valid = query(&mut h, method, line, end).await;
            assert!(has_result(&valid), "{method}: {valid}");
            for column in [end + 1, u32::MAX] {
                assert_eq!(query(&mut h, method, line, column).await, valid, "{method} at column {column}");
            }
            for (line, column) in [(line, split), (11, 0), (u32::MAX, u32::MAX)] {
                let result = query(&mut h, method, line, column).await;
                assert!(!has_result(&result), "{method} at ({line}, {column}): {result}");
            }
        }
        assert!(has(query(&mut h, "completion", 5, 3).await.as_array().unwrap(), "😀make"));
    }
}
