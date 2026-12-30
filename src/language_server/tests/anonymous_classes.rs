use serde_json::Value;
use serde_json::json;

use super::harness::Harness;
use super::harness::position;

const SOURCE: &str = "<?php
interface Goes { public function go(): int; }
class Root { protected const int INNER = 2; }
final class Outer
{
    private int $outer = 1;
    public function make(): Goes
    {
        return new class($this->outer) extends Root implements Goes {
            private const int LIMIT = 9;
            private ?Outer $cache = null;
            public function __construct(private readonly int $size) {}
            public function go(): int
            {
                $this->cache = null;
                return $this->size + self::LIMIT + $this->help();
            }
            private function help(): int { return 1; }
        };
    }
}
";

async fn at(h: &mut Harness, method: &str, offset: usize) -> Value {
    let position = position(SOURCE, offset);
    let params = json!({
        "textDocument": { "uri": h.url("a.php") },
        "position": { "line": position.line, "character": position.character },
        "context": { "includeDeclaration": true },
    });
    h.request(&format!("textDocument/{method}"), params).await
}

fn lines(result: &Value) -> Vec<u64> {
    result
        .as_array()
        .map_or(std::slice::from_ref(result), Vec::as_slice)
        .iter()
        .map(|location| location["range"]["start"]["line"].as_u64().unwrap())
        .collect()
}

#[tokio::test]
async fn members_of_anonymous_classes_answer_at_their_declaration() {
    let mut h = Harness::start(&[("a.php", SOURCE)]).await;
    for (declaration, usage) in [
        ("$cache =", "cache = null;\n                return"),
        ("$size)", "size +"),
        ("LIMIT =", "LIMIT +"),
        ("help(): int", "help();"),
    ] {
        let declaration = SOURCE.find(declaration).unwrap();
        let usage = SOURCE.find(usage).unwrap();
        for method in ["hover", "definition", "references", "documentHighlight"] {
            let from_declaration = at(&mut h, method, declaration).await;
            let mut from_usage = at(&mut h, method, usage).await;
            assert!(!from_declaration.is_null(), "{method} {}", &SOURCE[declaration..declaration + 9]);
            if method == "hover" {
                from_usage["range"] = from_declaration["range"].clone();
            }
            assert_eq!(from_declaration, from_usage, "{method}");
        }
        let position = at(&mut h, "definition", declaration).await["range"]["start"].clone();
        let params = json!({ "textDocument": { "uri": h.url("a.php") }, "position": position, "newName": "renamed" });
        let edit = h.request("textDocument/rename", params).await;
        assert!(edit.to_string().matches("renamed").count() >= 2, "{edit}");
    }
    let types = at(&mut h, "typeDefinition", SOURCE.find("$cache =").unwrap()).await;
    assert_eq!(lines(&types), [3]);
    let bodies = at(&mut h, "implementation", SOURCE.find("go(): int;").unwrap()).await;
    assert_eq!(lines(&bodies), [12]);
}

#[tokio::test]
async fn completion_in_an_anonymous_class_uses_its_own_scope() {
    let mut h = Harness::start(&[("a.php", SOURCE)]).await;
    h.open("a.php", SOURCE).await;
    for (version, (before, after, wanted, hidden)) in [
        ("return $this->", "size", "cache", "outer"),
        ("+ self::", "LIMIT", "LIMIT", "make"),
        ("+ parent::", "INNER", "INNER", "LIMIT"),
        ("new class($this->", "outer", "outer", "size"),
        ("function help(): se", "lf", "self", "cache"),
        ("function help(): pare", "nt", "parent", "cache"),
    ]
    .into_iter()
    .enumerate()
    {
        let source = SOURCE.replace("+ self::LIMIT", "+ self::LIMIT + parent::INNER");
        let source = if after.len() == 2 {
            source.replace("function help(): int", &format!("function help(): {}", &before[17..]))
        } else {
            source.replacen(&format!("{before}{after}"), before, 1)
        };
        h.change("a.php", &source, version as i32 + 2).await;
        let result =
            h.at_offset("textDocument/completion", "a.php", &source, source.find(before).unwrap() + before.len()).await;
        let labels: Vec<_> =
            result["items"].as_array().unwrap().iter().map(|item| item["label"].as_str().unwrap()).collect();
        assert!(labels.contains(&wanted) && !labels.contains(&hidden), "{before}: {labels:?}");
    }
}
