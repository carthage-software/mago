use serde_json::Value;
use serde_json::json;
use tower_lsp_server::gen_lsp_types::DocumentHighlight;

use crate::config::language_server::Provider;
use crate::language_server::ServerConfig;
use crate::language_server::position::offset_at_position;

use super::harness::Harness;
use super::harness::file;

async fn at(h: &mut Harness, source: &str, needle: &str) -> Value {
    h.at_offset("textDocument/documentHighlight", "a.php", source, source.find(needle).unwrap()).await
}

#[tokio::test]
async fn highlights_keep_lexical_scope_and_work_without_analyzer() {
    let source = "<?php\nfunction one($value) { $copy = fn() => $value; $own = fn($value) => $value; return $value; }\nfunction two($value) { return $value; }\n// $value\n";
    let config = ServerConfig { analyzer: false, ..ServerConfig::default() };
    let mut h =
        Harness::start_with(&[("a.php", source), ("b.php", "<?php $value = 1; echo $value;")], config, json!({})).await;
    for needle in ["$value) { $copy", "$value; $own", "$value; }\nfunction"] {
        let result = at(&mut h, source, needle).await;
        assert_eq!(result.as_array().unwrap().len(), 3, "{result}");
        assert!(result.as_array().unwrap().iter().all(|item| item["range"]["start"]["line"] == 1));
    }
    let inner = at(&mut h, source, "$value) =>").await;
    assert_eq!(inner.as_array().unwrap().len(), 2);
    assert!(at(&mut h, source, "$value\n").await.is_null());
}

#[tokio::test]
async fn member_highlights_include_declaration_and_known_read_write_kinds() {
    let source = "<?php\nclass Box { public int $value; function run() { $this->value = 1; return $this->value; } }\nclass Other { public int $value; function run() { return $this->value; } }\n";
    let mut h =
        Harness::start(&[("a.php", source), ("b.php", "<?php function useBox(Box $b) { return $b->value; }")]).await;
    for needle in ["$value; function run() { $this->value =", "value =", "value; } }\nclass"] {
        let result = at(&mut h, source, needle).await;
        assert_eq!(result.as_array().unwrap().len(), 3, "{result}");
        assert_eq!(
            result.as_array().unwrap().iter().map(|item| item["kind"].as_u64().unwrap()).collect::<Vec<_>>(),
            [1, 3, 2]
        );
        assert!(result.as_array().unwrap().iter().all(|item| item["range"]["start"]["line"] == 1));
    }
}

#[tokio::test]
async fn aliases_keep_their_namespace_binding_and_exact_utf16_prefix() {
    let source = "<?php\nnamespace Lib { class Thing {} }\nnamespace One { /*😀*/ use Lib\\Thing as Item; new Item(); new Item(); use Lib as L; new L\\Thing(); }\nnamespace Two { use Lib\\Thing as Item; new Item(); }\n";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let file = file(source);
    for needle in ["Item; new", "Item(); new"] {
        let result = at(&mut h, source, needle).await;
        let highlights: Vec<DocumentHighlight> = serde_json::from_value(result).unwrap();
        assert_eq!(highlights.len(), 3);
        for item in highlights {
            assert_eq!(item.range.start.line, 2);
            assert_eq!(
                &source[offset_at_position(&file, item.range.start) as usize
                    ..offset_at_position(&file, item.range.end) as usize],
                "Item"
            );
        }
    }
    let prefix = at(&mut h, source, "L\\Thing()").await;
    assert_eq!(prefix.as_array().unwrap().len(), 2);
    assert!(prefix.as_array().unwrap().iter().all(|item| item["range"]["end"]["character"].as_u64().unwrap()
        - item["range"]["start"]["character"].as_u64().unwrap()
        == 1));
    let mut config = ServerConfig::default();
    config.configuration.language_server.disable = vec![Provider::DocumentHighlight];
    let mut h = Harness::start_with(&[("a.php", source)], config, json!({})).await;
    assert!(at(&mut h, source, "Item; new").await.is_null());
}

#[tokio::test]
async fn constructor_and_invoke_highlights_include_certain_implicit_calls() {
    let source = "<?php\nclass Base { public function __construct() {} }\nclass Child extends Base {}\nfinal class Handler { public function __invoke(): void {} }\nfunction make(Handler $handler, ?Handler $maybe): void { new Base(); new Child(); $handler(); $maybe(); }\n";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let file = file(source);
    for (needle, expected) in [
        ("__construct", vec![("__construct", 1), ("Base(); new", 2), ("Child(); $handler", 2)]),
        ("__invoke", vec![("__invoke", 1), ("$handler(); $maybe", 2)]),
    ] {
        let result = at(&mut h, source, needle).await;
        let highlights: Vec<DocumentHighlight> = serde_json::from_value(result).unwrap();
        let found: Vec<_> = highlights
            .iter()
            .map(|item| {
                (offset_at_position(&file, item.range.start) as usize, serde_json::to_value(item.kind).unwrap())
            })
            .collect();
        let expected: Vec<_> = expected.into_iter().map(|(at, kind)| (source.find(at).unwrap(), json!(kind))).collect();
        assert_eq!(found, expected, "{needle}");
    }
}

#[tokio::test]
async fn highlights_include_argument_labels() {
    let source = "<?php
function grow(int $size): int { return $size; }
final class Box {
    public function __construct(public int $width) { echo $width; }
}
function run(): void {
    grow(size: 1);
    $box = new Box(width: 2);
    echo $box->width, other(size: 3);
}
";
    let mut h =
        Harness::start(&[("a.php", source), ("b.php", "<?php function other(int $size): int { return $size; }")]).await;
    for (needles, lines) in [
        (["$size): int", "$size; }", "size: 1"].as_slice(), [1, 1, 6].as_slice()),
        (&["$width) {", "$width; }", "width: 2", "width, other"], &[3, 3, 7, 8]),
        (&["size: 3"], &[8]),
    ] {
        for needle in needles {
            let result = at(&mut h, source, needle).await;
            let found: Vec<_> = result
                .as_array()
                .unwrap()
                .iter()
                .map(|item| item["range"]["start"]["line"].as_u64().unwrap())
                .collect();
            assert_eq!(found, lines, "{needle}: {result}");
        }
    }
}
