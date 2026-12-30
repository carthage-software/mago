use serde_json::Value;
use serde_json::json;

use super::harness::Harness;
use super::harness::apply;
use super::harness::cursor;
use super::harness::find;
use super::harness::labels;
use super::harness::position;

async fn complete(marked: &str, trigger: Option<&str>) -> (String, Vec<Value>) {
    let (source, offset) = cursor(marked);
    let mut h = Harness::start(&[("a.php", "<?php")]).await;
    h.open("a.php", &source).await;
    let mut params = json!({ "textDocument": { "uri": h.url("a.php") }, "position": position(&source, offset) });
    if let Some(trigger) = trigger {
        params["context"] = json!({ "triggerKind": 2, "triggerCharacter": trigger });
    }
    let result = h.request("textDocument/completion", params).await;
    (source, result["items"].as_array().cloned().unwrap_or_default())
}

const USER: &str = "<?php\nfunction run(): void {\n    $user = ['name' => 'Ada', 'age' => 36];\n";

#[tokio::test]
async fn bracket_offers_quoted_keys_of_a_local_shape() {
    for (marked, trigger, expected) in [
        (format!("{USER}    echo $user[|];\n}}\n"), Some("["), format!("{USER}    echo $user['name'];\n}}\n")),
        (format!("{USER}    echo $user[|"), None, format!("{USER}    echo $user['name'")),
    ] {
        let (source, items) = complete(&marked, trigger).await;
        assert_eq!(labels(&items), ["age", "name"], "{marked}");
        assert_eq!(items[0]["detail"], "int(36)", "{marked}");
        assert_eq!(apply(&source, find(&items, "name")), expected);
    }
}

#[tokio::test]
async fn quotes_offer_escaped_keys_and_keep_the_typed_quote() {
    let (source, items) = complete(&format!("{USER}    echo $user['na|'];\n}}\n"), None).await;
    assert_eq!(labels(&items), ["age", "name"]);
    assert!(apply(&source, find(&items, "name")).contains("echo $user['name'];"));

    let (source, items) = complete(&format!("{USER}    echo $user[\"|\"];\n}}\n"), Some("\"")).await;
    assert!(apply(&source, find(&items, "age")).contains("echo $user[\"age\"];"));

    let (source, items) = complete(&format!("{USER}    echo $user['|"), Some("'")).await;
    assert!(apply(&source, find(&items, "name")).ends_with("echo $user['name"));

    let marked = "<?php\nfunction run(): void {\n    $a = ['it\\'s' => 1, 'a$b' => 2];\n    echo $a[|];\n}\n";
    let (source, items) = complete(marked, Some("[")).await;
    assert!(apply(&source, find(&items, "it's")).contains("echo $a['it\\'s'];"));
    let (source, items) = complete(&marked.replace("$a[|]", "$a[\"|\"]"), Some("\"")).await;
    assert!(apply(&source, find(&items, "a$b")).contains("echo $a[\"a\\$b\"];"));
}

#[tokio::test]
async fn keys_follow_docblock_shapes_nested_keys_properties_and_calls() {
    let cases = [
        (
            "<?php\n/** @param array{id: int, tags: list<string>} $row */\nfunction run(array $row): void { echo $row[|]; }\n",
            vec!["id", "tags"],
        ),
        (
            "<?php\nfunction run(): void {\n    $config = ['db' => ['host' => 'x', 'port' => 1]];\n    echo $config['db'][|];\n}\n",
            vec!["host", "port"],
        ),
        (
            "<?php\nfinal class Box {\n    /** @var array{debug: bool, level: int} */\n    private array $options = ['debug' => false, 'level' => 1];\n    public function run(): void { echo $this->options[|]; }\n}\n",
            vec!["debug", "level"],
        ),
        (
            "<?php\n/** @return array{theme: string} */\nfunction settings(): array { return ['theme' => 'dark']; }\necho settings()[|];\n",
            vec!["theme"],
        ),
        ("<?php\nfunction run(): void {\n    $pair = [10, 'a'];\n    echo $pair[|];\n}\n", vec!["0", "1"]),
    ];
    for (marked, expected) in cases {
        let (_, items) = complete(marked, Some("[")).await;
        assert_eq!(labels(&items), expected, "{marked}");
    }
}

#[tokio::test]
async fn unfinished_keys_read_the_last_known_type_of_the_variable() {
    let source =
        "<?php\nfunction run(): void {\n    $config = ['db' => ['host' => 'x', 'port' => 1]];\n    $config['db']['h|";
    let (source, items) = complete(source, None).await;
    assert_eq!(labels(&items), ["host", "port"]);
    assert!(apply(&source, find(&items, "host")).ends_with("$config['db']['host"));
}

#[tokio::test]
async fn key_triggers_stay_quiet_without_a_known_shape() {
    for (marked, trigger) in [
        ("<?php\nfunction run(array $items): void { echo $items[|]; }\n", "["),
        ("<?php\n$values = [|];\n", "["),
        ("<?php\necho '|';\n", "'"),
        ("<?php\necho \"|\";\n", "\""),
    ] {
        let (_, items) = complete(marked, Some(trigger)).await;
        assert!(items.is_empty(), "{marked}: {:?}", labels(&items));
    }

    let (_, items) = complete("<?php\nfunction run(array $items): void { echo $items[strl|]; }\n", None).await;
    assert!(labels(&items).contains(&"strlen"), "{:?}", labels(&items));
}
