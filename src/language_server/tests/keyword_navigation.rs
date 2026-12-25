use serde_json::Value;

use super::harness::Harness;

const SOURCE: &str = r"<?php
class Base
{
    public function __construct() {}
}

final class Child extends Base
{
    public static function make(): static { return new static(); }

    public function copy(): self { return new self(); }

    public function same(): self { return $this; }

    public function __construct() { parent::__construct(); }

    public static function counter(): int { static $count = 0; return ++$count; }
}
";

async fn at(h: &mut Harness, method: &str, marker: &str, delta: usize) -> Value {
    h.at_offset(method, "a.php", SOURCE, SOURCE.find(marker).unwrap() + delta).await
}

#[tokio::test]
async fn self_static_and_parent_keywords_name_their_classes() {
    let mut h = Harness::start(&[("a.php", SOURCE)]).await;
    for (marker, delta, line) in [
        ("): static {", 4, 6),
        ("new static()", 5, 6),
        ("): self {", 4, 6),
        ("new self()", 5, 6),
        ("parent::__construct", 1, 1),
    ] {
        let definition = at(&mut h, "textDocument/definition", marker, delta).await;
        assert_eq!(definition["range"]["start"]["line"], line, "{marker}+{delta}: {definition}");
        let hover = at(&mut h, "textDocument/hover", marker, delta).await;
        let class = if line == 1 { "class Base" } else { "final class Child" };
        assert!(hover["contents"]["value"].as_str().is_some_and(|text| text.contains(class)), "{marker}: {hover}");
    }

    let this = at(&mut h, "textDocument/definition", "$this; }", 1).await;
    assert_eq!(this["range"]["start"]["line"], 6, "{this}");

    for (marker, delta) in [("public static function make", 8), ("static $count", 1)] {
        for method in ["textDocument/definition", "textDocument/hover"] {
            let result = at(&mut h, method, marker, delta).await;
            assert!(result.is_null(), "{method} {marker}: {result}");
        }
    }
}
