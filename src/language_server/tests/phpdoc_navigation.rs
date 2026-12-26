use serde_json::Value;

use super::harness::Harness;
use super::harness::position;

const LIBRARY: &str = r"<?php
namespace Lib;

/** @template T */
interface Contract {}

/** @template T */
final class Box {}

final class Item {}

final class Thing {}

final class T {}
";

const SOURCE: &str = r"<?php
namespace App;

use Lib\Box;
use Lib\Contract;
use Lib\Item;
use Lib\T;
use Lib\Thing as Alias;

/**
 * @template T
 *
 * @implements Contract<T>
 */
final class Holder implements Contract
{
    /**
     * @param Alias $thing
     * @param T $value
     *
     * @return Box<Item>
     */
    public function hold(Alias $thing, mixed $value): Box
    {
        return new Box();
    }
}
";

async fn at(h: &mut Harness, method: &str, marker: &str, delta: usize) -> Value {
    h.at_offset(method, "b.php", SOURCE, SOURCE.find(marker).unwrap() + delta).await
}

fn target(location: &Value) -> (String, u64) {
    let uri = location["uri"].as_str().unwrap();
    (uri.rsplit('/').next().unwrap().to_owned(), location["range"]["start"]["line"].as_u64().unwrap())
}

#[tokio::test]
async fn phpdoc_class_names_navigate_like_code_references() {
    let mut h = Harness::start(&[("a.php", LIBRARY), ("b.php", SOURCE)]).await;

    let hover = at(&mut h, "textDocument/hover", "@param Alias", 8).await;
    assert!(hover["contents"]["value"].as_str().unwrap().contains("final class Thing"), "{hover}");
    let start = SOURCE.find("@param Alias").unwrap() + 7;
    assert_eq!(hover["range"]["start"]["character"], position(SOURCE, start).character, "{hover}");

    for (marker, delta, line) in [("@param Alias", 8, 11), ("@return Box<Item>", 9, 7), ("@return Box<Item>", 13, 9)] {
        let definition = at(&mut h, "textDocument/definition", marker, delta).await;
        assert_eq!(target(&definition), ("a.php".to_owned(), line), "{marker}+{delta}: {definition}");
    }

    let implementations = at(&mut h, "textDocument/implementation", "@implements Contract<T>", 13).await;
    assert_eq!(implementations.as_array().unwrap().iter().map(target).collect::<Vec<_>>(), [("b.php".to_owned(), 14)]);

    let hierarchy = at(&mut h, "textDocument/prepareTypeHierarchy", "@implements Contract<T>", 13).await;
    assert_eq!(hierarchy[0]["name"], "Lib\\Contract", "{hierarchy}");

    let position = position(SOURCE, SOURCE.find("@return Box<Item>").unwrap() + 9);
    let references = h
        .request(
            "textDocument/references",
            serde_json::json!({
                "textDocument": { "uri": h.url("b.php") },
                "position": { "line": position.line, "character": position.character },
                "context": { "includeDeclaration": true },
            }),
        )
        .await;
    let mut found: Vec<_> = references.as_array().unwrap().iter().map(target).collect();
    found.sort();
    let expected = [("a.php", 7), ("b.php", 3), ("b.php", 20), ("b.php", 22), ("b.php", 24)];
    assert_eq!(found, expected.map(|(file, line)| (file.to_owned(), line)), "{references}");
}

#[tokio::test]
async fn references_and_highlights_include_phpdoc_names() {
    let library = "<?php namespace Lib; final class Item {} final class T {}";
    let direct = "<?php namespace App; use Lib\\Item; /** @return list<Item> Items, like {@see \\Lib\\Item}. */ function a(Item $item): array { return [new Item()]; }";
    let aliased =
        "<?php namespace App; use Lib\\Item as Entry; /** @param Entry $x */ function b($x): void { new Entry(); }";
    let documented = "<?php namespace App; /** @var \\Lib\\Item|null $value 'Item' */ $value = null;";
    let templated = "<?php namespace App; use Lib\\T; /** @template T @param T $x */ function c($x): void {} /** @var T */ $t = new T();";
    let files =
        [("a.php", library), ("b.php", direct), ("c.php", aliased), ("d.php", documented), ("e.php", templated)];
    let mut h = Harness::start(&files).await;
    let text = |name: &str, range: &Value| {
        let source = files.iter().find(|(file, _)| *file == name).unwrap().1;
        let column = |end: &str| range[end]["character"].as_u64().unwrap() as usize;
        source[column("start")..column("end")].to_owned()
    };
    let start = |source: &str, needle: &str| source.find(needle).unwrap() as u32;

    for (name, offset, expected) in [
        (
            "a.php",
            start(library, "Item"),
            vec![
                "a.php Item",
                "b.php Lib\\Item",
                "b.php Item",
                "b.php \\Lib\\Item",
                "b.php Item",
                "b.php Item",
                "c.php Lib\\Item",
                "c.php Entry",
                "c.php Entry",
                "d.php \\Lib\\Item",
            ],
        ),
        ("a.php", start(library, "T {"), vec!["a.php T", "e.php Lib\\T", "e.php T", "e.php T"]),
        ("c.php", start(aliased, "Entry;"), vec!["c.php Entry", "c.php Entry", "c.php Entry"]),
    ] {
        let references = h
            .request(
                "textDocument/references",
                serde_json::json!({
                    "textDocument": { "uri": h.url(name) },
                    "position": { "line": 0, "character": offset },
                    "context": { "includeDeclaration": true },
                }),
            )
            .await;
        let mut found: Vec<_> = references
            .as_array()
            .unwrap()
            .iter()
            .map(|location| {
                let (file, _) = target(location);
                (file.clone(), location["range"]["start"]["character"].as_u64(), text(&file, &location["range"]))
            })
            .collect();
        found.sort();
        let found: Vec<_> = found.iter().map(|(file, _, text)| format!("{file} {text}")).collect();
        assert_eq!(found, expected, "{name}:{offset}");
    }

    for (name, source, needles, count) in [
        ("b.php", direct, ["Item;", "Item>", "Item}", "Item()"].as_slice(), 5),
        ("c.php", aliased, &["Entry;", "Entry $x", "Entry()"], 3),
        ("d.php", documented, &["Item|"], 1),
        ("e.php", templated, &["T;", "T */ $t", "T()"], 3),
    ] {
        for needle in needles {
            let highlights = h.at("textDocument/documentHighlight", name, 0, start(source, needle)).await;
            let found: Vec<_> =
                highlights.as_array().unwrap().iter().map(|highlight| text(name, &highlight["range"])).collect();
            assert_eq!(found.len(), count, "{name} {needle}: {found:?}");
            assert!(found.iter().all(|found| needle.starts_with(found.as_str())), "{name} {needle}: {found:?}");
        }
    }
}

#[tokio::test]
async fn phpdoc_templates_shadow_class_names() {
    let mut h = Harness::start(&[("a.php", LIBRARY), ("b.php", SOURCE)]).await;
    for marker in ["@param T $value", "@implements Contract<T>"] {
        let delta = marker.rfind('T').unwrap();
        for method in ["textDocument/definition", "textDocument/hover"] {
            let result = at(&mut h, method, marker, delta).await;
            assert!(result.is_null(), "{method} {marker}: {result}");
        }
    }
}

#[tokio::test]
async fn phpdoc_links_navigate_to_their_class() {
    let source =
        "<?php namespace App; use Lib\\Item; /** Like {@see Item::run()}, {@see https://a.b/Item}. */ class User {}";
    let mut h = Harness::start(&[("a.php", LIBRARY), ("c.php", source)]).await;
    let column = |marker: &str, delta| (source.find(marker).unwrap() + delta) as u32;
    let definition = h.at("textDocument/definition", "c.php", 0, column("Item::", 1)).await;
    assert_eq!(target(&definition), ("a.php".to_owned(), 9), "{definition}");
    assert!(h.at("textDocument/hover", "c.php", 0, column("Item::", 1)).await.to_string().contains("final class Item"));
    assert!(h.at("textDocument/definition", "c.php", 0, column("b/Item", 3)).await.is_null());
}
