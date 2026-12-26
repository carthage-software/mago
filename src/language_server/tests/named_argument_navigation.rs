use std::collections::BTreeSet;

use serde_json::Value;
use serde_json::json;

use super::harness::Harness;
use super::harness::position;

const LIBRARY: &str = r"<?php
function scale(int $factor, int $by = 1): int { return $factor * $by; }

final class Point
{
    public function __construct(public int $x, private int $y = 0) { $x++; }

    public function move(int $x): self { $this->x += $x; return $this; }

    public function sum(): int { return $this->x + $this->y; }
}
";
const CALLER: &str = r"<?php
$point = new Point(x: 1, y: 2);
$point->move(x: scale(factor: 2, by: 3));
echo $point->x;
";

async fn lines(
    h: &mut Harness,
    method: &str,
    name: &str,
    source: &str,
    marker: &str,
    delta: usize,
) -> BTreeSet<String> {
    let position = position(source, source.find(marker).unwrap() + delta);
    let result = h
        .request(
            method,
            json!({
                "textDocument": { "uri": h.url(name) },
                "position": position,
                "context": { "includeDeclaration": true },
            }),
        )
        .await;
    let locations = match result {
        Value::Array(locations) => locations,
        Value::Null => Vec::new(),
        location => vec![location],
    };
    let found: BTreeSet<_> = locations
        .iter()
        .map(|location| {
            let start = &location["range"]["start"];
            let file = location["uri"].as_str().unwrap().rsplit('/').next().unwrap();
            format!("{file}:{}:{}", start["line"], start["character"])
        })
        .collect();
    assert_eq!(found.len(), locations.len(), "{marker}: a location is listed twice");
    found
}

fn set(locations: &[&str]) -> BTreeSet<String> {
    locations.iter().map(ToString::to_string).collect()
}

#[tokio::test]
async fn argument_labels_lead_to_the_parameters_they_name() {
    let mut h = Harness::start(&[("a.php", LIBRARY), ("b.php", CALLER)]).await;
    for (marker, delta, declaration) in [
        ("factor: 2", 0, "a.php:1:19"),
        ("by: 3", 1, "a.php:1:32"),
        ("x: 1", 0, "a.php:5:43"),
        ("x: scale", 0, "a.php:7:29"),
    ] {
        let found = lines(&mut h, "textDocument/definition", "b.php", CALLER, marker, delta).await;
        assert_eq!(found, set(&[declaration]), "{marker}");
    }
}

#[tokio::test]
async fn parameter_references_include_argument_labels() {
    let mut h = Harness::start(&[("a.php", LIBRARY), ("b.php", CALLER)]).await;
    let factor = set(&["a.php:1:19", "a.php:1:55", "b.php:2:22"]);
    for (name, source, marker, delta) in
        [("a.php", LIBRARY, "$factor,", 1), ("a.php", LIBRARY, "$factor *", 1), ("b.php", CALLER, "factor: 2", 0)]
    {
        let found = lines(&mut h, "textDocument/references", name, source, marker, delta).await;
        assert_eq!(found, factor, "{marker}");
    }

    let moved = lines(&mut h, "textDocument/references", "a.php", LIBRARY, "$x): self", 1).await;
    assert_eq!(moved, set(&["a.php:7:29", "a.php:7:53", "b.php:2:13"]));
}

#[tokio::test]
async fn promoted_parameter_references_include_the_property() {
    let mut h = Harness::start(&[("a.php", LIBRARY), ("b.php", CALLER)]).await;
    let all = set(&["a.php:5:43", "a.php:5:69", "a.php:7:48", "a.php:9:47", "b.php:1:19", "b.php:3:13"]);
    for (name, source, marker, delta) in [
        ("a.php", LIBRARY, "$x, private", 1),
        ("a.php", LIBRARY, "$x++", 1),
        ("a.php", LIBRARY, "x + $this", 0),
        ("b.php", CALLER, "x: 1", 0),
        ("b.php", CALLER, "x;", 0),
    ] {
        let found = lines(&mut h, "textDocument/references", name, source, marker, delta).await;
        assert_eq!(found, all, "{marker}");
    }
}
