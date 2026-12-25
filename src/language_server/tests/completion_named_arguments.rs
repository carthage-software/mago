use mago_php_version::PHPVersion;
use serde_json::Value;
use serde_json::json;

use crate::language_server::ServerConfig;

use super::harness::Harness;
use super::harness::assert_valid_php;
use super::harness::find;
use super::harness::labels;

const LIBRARY: &str = r"<?php namespace Demo;
function deliver(string $message = '', int $priority = 0, bool $urgent = false): void {}
class Client {
    public function __construct(string $name = '', int $priority = 0) {}
    public function send(string $message = '', int $priority = 0): void {}
    public static function build(int $priority = 0): self { return new self(); }
}
class Child extends Client {}
class Alternate { public function send(string $body = '', int $priority = 0): void {} }
class Swapped { public function send(int $priority = 0, string $message = ''): void {} }
class Magic { public function __call(string $name, array $arguments): mixed { return null; } }
function client(): Client { return new Client(); }
/** @no-named-arguments */ function positional(int $priority = 0): void {}
function café(string $名 = ''): void {}
function cases(int $value = 0, int $Value = 0): void {}
";

fn named_labels(items: &[Value]) -> Vec<&str> {
    let mut labels = labels(items);
    labels.retain(|label| label.ends_with(':'));
    labels.sort_unstable();
    labels
}

/// Apply a named argument and type `value` after it; return the offset past the value too.
fn apply(source: &str, item: &Value, value: &str) -> (String, usize) {
    assert_ne!(item["insertTextFormat"], 2, "named argument edits must be plain text: {item}");
    let mut item = item.clone();
    let text = item["textEdit"]["newText"].as_str().unwrap().to_owned() + value;
    item["textEdit"]["newText"] = json!(text);
    let applied = super::harness::apply(source, &item);
    let offset = applied.rfind(&text).unwrap() + text.len();
    (applied, offset)
}

async fn check_binding(h: &mut Harness, source: &str, offset: usize, parameter: u32) {
    assert_valid_php(source);
    h.edit("a.php", source).await;
    let signature = h.at_offset("textDocument/signatureHelp", "a.php", source, offset).await;
    assert_eq!(signature["activeParameter"], parameter, "{source}: {signature}");
}

#[tokio::test]
async fn named_argument_completion_resolves_functions_aliases_and_methods() {
    let mut h = Harness::start(&[("lib.php", LIBRARY), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for (marked, parameter) in [
        ("<?php \\Demo\\deliver(pr<cursor>);", 1),
        ("<?php namespace Demo; deliver(pr<cursor>);", 1),
        ("<?php namespace App; use function Demo\\deliver as send; send(pr<cursor>);", 1),
        ("<?php new \\Demo\\Child(pr<cursor>);", 1),
        ("<?php \\Demo\\Client::build(pr<cursor>);", 0),
        ("<?php \\Demo\\client()->send(pr<cursor>);", 1),
        ("<?php function f(\\Demo\\Client $c): void { $c->send(pr<cursor>); }", 1),
        ("<?php function f(?\\Demo\\Client $c): void { $c?->send(pr<cursor>); }", 1),
    ] {
        let (source, items) = h.complete_marked(marked).await;
        let item = find(&items, "priority:");
        assert_eq!(item["textEdit"]["newText"], "priority: ");
        let (applied, offset) = apply(&source, item, "3");
        assert_eq!(applied, marked.replace("pr<cursor>", "priority: 3"));
        check_binding(&mut h, &applied, offset, parameter).await;
    }
}

#[tokio::test]
async fn named_argument_completion_excludes_bound_parameters_and_preserves_colons() {
    let mut h = Harness::start(&[("lib.php", LIBRARY), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for (marked, name, excluded) in [
        ("<?php \\Demo\\deliver('x', <cursor>urgent: true, priority: 3);", "urgent", &["message:", "priority:"][..]),
        (
            "<?php \\Demo\\deliver(message: implode(',', ['a', 'b']), /* comma, */ pr<cursor>iority: 3);",
            "priority",
            &["message:"][..],
        ),
        ("<?php \\Demo\\cases(value: 1, <cursor>Value: 2);", "Value", &["value:"][..]),
    ] {
        let (source, items) = h.complete_marked(marked).await;
        let item = find(&items, &format!("{name}:"));
        assert_eq!(item["textEdit"]["newText"], name);
        assert_eq!(apply(&source, item, "").0, source);
        for label in excluded {
            assert!(!named_labels(&items).contains(label), "{marked}: {items:?}");
        }
    }
}

#[tokio::test]
async fn named_argument_completion_agrees_across_union_receivers() {
    let mut h = Harness::start(&[("lib.php", LIBRARY), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    let marked = "<?php function f(\\Demo\\Client|\\Demo\\Alternate $c): void { $c->send(<cursor>); }";
    let (source, items) = h.complete_marked(marked).await;
    assert_eq!(named_labels(&items), ["priority:"], "{items:?}");
    let (applied, offset) = apply(&source, find(&items, "priority:"), "3");
    assert_eq!(applied, marked.replace("<cursor>", "priority: 3"));
    check_binding(&mut h, &applied, offset, 1).await;
    for marked in [
        "<?php function f(\\Demo\\Client|\\Demo\\Swapped $c): void { $c->send('x', <cursor>); }",
        "<?php function f(\\Demo\\Client|string $c): void { $c->send(pr<cursor>); }",
        "<?php function f(\\Demo\\Client|Missing $c): void { $c->send(pr<cursor>); }",
    ] {
        let (_, items) = h.complete_marked(marked).await;
        assert!(named_labels(&items).is_empty(), "{marked}: {items:?}");
    }
}

#[tokio::test]
async fn named_argument_completion_keeps_each_target_detail_and_description() {
    let library = r"<?php namespace Demo;
class A {
    /** @param int $value Numeric **input**. */
    public function send(int $value = 1): void {}
}
class B {
    /** @param string $value Text **input**. */
    public function send(string $value = 'x'): void {}
}
class InheritedA extends A {}
class InheritedB extends A {}
/** @param int $value Numeric **input**. */
function left(int $value = 1): void {}
/** @param string $value Text **input**. */
function right(string $value = 'x'): void {}
";
    for format in ["markdown", "plaintext"] {
        let mut h = Harness::start_as(
            &[("lib.php", library), ("a.php", "<?php")],
            json!({"textDocument":{"completion":{"completionItem":{"documentationFormat":[format]}}}}),
        )
        .await;
        h.open("a.php", "<?php").await;
        for (marked, owners, declarations) in [
            (
                r"<?php function inspect(\Demo\A|\Demo\B $receiver): void { $receiver->send(va<cursor>lue: 1); }",
                [r"Demo\A::send", r"Demo\B::send"],
                ["int $value = 1", "string $value = 'x'"],
            ),
            (
                r"<?php function inspect(bool $pick): void { $call = $pick ? \Demo\left(...) : \Demo\right(value: ?); $call(va<cursor>lue: 1); }",
                [r"Demo\left", r"Demo\right"],
                ["int $value = 1", "string $value"],
            ),
        ] {
            let (source, items) = h.complete_marked(marked).await;
            assert_eq!(named_labels(&items), ["value:"], "{items:?}");
            let item = find(&items, "value:");
            assert_eq!(item["textEdit"]["newText"], "value");
            assert_eq!(apply(&source, item, "").0, source);
            assert_eq!(item["documentation"]["kind"], format, "{item}");
            let detail = item["detail"].as_str().unwrap();
            let document = item["documentation"]["value"].as_str().unwrap();
            for (owner, declaration) in owners.into_iter().zip(declarations) {
                assert!(detail.contains(owner) && detail.contains(declaration), "{item}");
                assert!(document.contains(owner) && document.contains(declaration), "{item}");
            }
            for description in ["Numeric **input**.", "Text **input**."] {
                assert!(document.contains(description), "{item}");
            }
            assert_eq!(document.contains("```php\n"), format == "markdown", "{item}");
        }
        let (_, items) = h.complete_marked(r"<?php function inspect(\Demo\InheritedA|\Demo\InheritedB $receiver): void { $receiver->send(va<cursor>lue: 1); }").await;
        let item = find(&items, "value:");
        assert_eq!(item["detail"], "int $value = 1", "{item}");
        assert_eq!(item["documentation"], json!({"kind":format,"value":"Numeric **input**."}), "{item}");
    }
}

#[tokio::test]
async fn named_argument_completion_hides_anonymous_callable_ids() {
    let marked = r"<?php
function inspect(bool $pick): void {
    $call = $pick
        ? function(int $value = 1): int { return $value; }
        : fn(string $value = 'x'): string => $value;
    $call(va<cursor>lue: 1);
}";
    let mut h = Harness::start(&[("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    let (source, items) = h.complete_marked(marked).await;
    assert_eq!(named_labels(&items), ["value:"], "{items:?}");
    let item = find(&items, "value:");
    assert_eq!(apply(&source, item, "").0, source);
    let detail = item["detail"].as_str().unwrap();
    assert!(detail.contains("closure: int $value = 1"), "{item}");
    assert!(detail.contains("arrow function: string $value = 'x'"), "{item}");
    let document = item["documentation"]["value"].as_str().unwrap();
    for text in [detail, document] {
        assert!(text.contains("closure") && text.contains("arrow function"), "{item}");
        assert!(!text.contains("{closure:") && !text.contains("a.php"), "{item}");
    }
}

#[tokio::test]
async fn named_argument_completion_handles_empty_and_unclosed_calls() {
    let mut h = Harness::start(&[("lib.php", LIBRARY), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for marked in [
        "<?php \\Demo\\deliver(<cursor>);",
        "<?php \\Demo\\deliver(message: 'x', pr<cursor>",
        "<?php \\Demo\\deliver(<cursor>\n$x = 1;",
        "<?php function f() { \\Demo\\deliver(message: 'x', pr<cursor>\n}",
        "<?php function f($a) { new \\Demo\\Client(<cursor>\n    if ($a) { b(); }\n}",
        "<?php function f() { \\Demo\\deliver(fn() => 1, pr<cursor>\n    $x = [1, 2];\n}",
        "<?php $c = new \\Demo\\Client(); $c->send(<cursor>\nreturn $c;",
    ] {
        let (source, items) = h.complete_marked(marked).await;
        let item = find(&items, "priority:");
        assert_eq!(item["textEdit"]["newText"], "priority: ", "{marked}");
        let expected = marked.replace("pr<cursor>", "<cursor>").replace("<cursor>", "priority: 3");
        assert_eq!(apply(&source, item, "3").0, expected);
    }
    let marked = "<?php function f() { \\Demo\\deliver(pr<cursor>iority: 3\n}";
    let (source, items) = h.complete_marked(marked).await;
    let item = find(&items, "priority:");
    assert_eq!(item["textEdit"]["newText"], "priority");
    assert_eq!(apply(&source, item, "").0, source);
    for marked in [
        "<?php \\Demo\\deliver(['v' => pr<cursor>\n$x = 1;",
        "<?php function f() { \\Demo\\deliver(message: pr<cursor>\n}",
        "<?php \\Demo\\deliver('x' . pr<cursor>\n$x = 1;",
    ] {
        let (_, items) = h.complete_marked(marked).await;
        assert!(named_labels(&items).is_empty(), "{marked}: {items:?}");
    }
}

#[tokio::test]
async fn named_argument_completion_keeps_unclosed_call_arguments_on_the_cursor_line() {
    let mut h = Harness::start(&[("lib.php", LIBRARY), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for (arguments, expected) in [
        ("<cursor>, 2", &[][..]),
        ("pr<cursor>, 2", &[][..]),
        ("<cursor>, 2, // note\n    3", &[][..]),
        ("<cursor>, message: 'x'", &["priority:", "urgent:"][..]),
        ("'x', <cursor>, urgent: true", &["priority:"][..]),
        ("<cursor> /* note */, message: 'x'", &["priority:", "urgent:"][..]),
    ] {
        for marked in [
            format!("<?php \\Demo\\deliver({arguments}"),
            format!("<?php function f() {{\n    \\Demo\\deliver({arguments}\n    return 1;\n}}"),
        ] {
            let (_, items) = h.complete_marked(&marked).await;
            assert_eq!(named_labels(&items), expected, "{marked}: {items:?}");
        }
    }
}

#[tokio::test]
async fn named_argument_completion_keeps_later_lines_of_calls_unclosed_at_end_of_file() {
    let mut h = Harness::start(&[("lib.php", LIBRARY), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for (marked, expected) in [
        ("<?php \\Demo\\deliver('x',\n    <cursor>\n    , urgent: true", &["priority:"][..]),
        ("<?php \\Demo\\deliver(<cursor> // c\n    , message: 'x'", &["priority:", "urgent:"][..]),
        ("<?php \\Demo\\deliver(<cursor>\r\n    , message: 'x'", &["priority:", "urgent:"][..]),
        ("<?php \\Demo\\deliver(<cursor> /* multi\n line */, message: 'x'", &["priority:", "urgent:"][..]),
        (
            "<?php function f() {\n    \\Demo\\deliver(<cursor> /* multi\n line */, message: 'x'\n    return 1;\n}",
            &["priority:", "urgent:"][..],
        ),
        (
            "<?php function f() {\n    \\Demo\\deliver(<cursor> /** multi\n line */, message: 'x'\n    return 1;\n}",
            &["priority:", "urgent:"][..],
        ),
    ] {
        let (_, items) = h.complete_marked(marked).await;
        assert_eq!(named_labels(&items), expected, "{marked}: {items:?}");
    }
}

#[tokio::test]
async fn named_argument_completion_uses_property_types_for_static_calls() {
    let mut h = Harness::start(&[("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for (head, expected) in [
        ("foreach ($this->kind::create(<cursor>", &["name:", "size:"][..]),
        ("foreach ($this->kind::create('a', <cursor>", &["size:"][..]),
        ("$x = match ($this->kind::create(<cursor>", &["name:", "size:"][..]),
        ("if ($this->kind::create(<cursor>", &["name:", "size:"][..]),
    ] {
        let marked = format!(
            "<?php
class Kind {{ public static function create(bool $flag, string $mode = 'x'): Kind {{ return new Kind(); }} }}
class Bus {{ public static function create(string $name, int $size = 0): Bus {{ return new Bus(); }} }}
final class Controller {{
    private Bus $kind;
    public function run(): int {{
        {head}
        return 1;
    }}
}}"
        );
        let (_, items) = h.complete_marked(&marked).await;
        assert_eq!(named_labels(&items), expected, "{marked}: {items:?}");
    }
}

#[tokio::test]
async fn named_argument_completion_declines_values_unpacking_magic_and_declarations() {
    let mut h = Harness::start(&[("lib.php", LIBRARY), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for marked in [
        "<?php \\Demo\\deliver(message: pr<cursor>);",
        "<?php \\Demo\\deliver(['value' => pr<cursor>]);",
        "<?php \\Demo\\deliver('x' . pr<cursor>);",
        "<?php \\Demo\\deliver(...$values, pr<cursor>);",
        "<?php \\Demo\\deliver(...<cursor>);",
        "<?php \\Demo\\positional(pr<cursor>);",
        "<?php (new \\Demo\\Magic())->send(pr<cursor>);",
        "<?php function deliver(pr<cursor>) {}",
        "<?php $fn = function ($priority) use (pr<cursor>) {};",
        "<?php $fn = fn(pr<cursor>) => 1;",
        "<?php \\Demo\\deliver(function () { pr<cursor>; });",
    ] {
        let (_, items) = h.complete_marked(marked).await;
        assert!(named_labels(&items).is_empty(), "{marked}: {items:?}");
    }
}

#[tokio::test]
async fn named_argument_completion_obeys_php_version_and_plain_unicode_edits() {
    let mut config = ServerConfig::default();
    config.configuration.php_version = PHPVersion::PHP74;
    let mut h = Harness::start_with(&[("a.php", "<?php function send($priority = 0) {}")], config, json!({})).await;
    h.open("a.php", "<?php function send($priority = 0) {}").await;
    let (_, items) = h.complete_marked("<?php function send($priority = 0) {} send(pr<cursor>);").await;
    assert!(named_labels(&items).is_empty(), "{items:?}");
    for snippets in [false, true] {
        let capabilities = json!({"textDocument": {"completion": {"completionItem": {"snippetSupport": snippets}}}});
        let mut h = Harness::start_as(&[("lib.php", LIBRARY), ("a.php", "<?php")], capabilities).await;
        h.open("a.php", "<?php").await;
        let marked = "<?php /* 😀 */ \\Demo\\café(名<cursor>);";
        let (source, items) = h.complete_marked(marked).await;
        let item = find(&items, "名:");
        assert_eq!(item["textEdit"]["newText"], "名: ");
        let (applied, offset) = apply(&source, item, "'x'");
        assert_eq!(applied, marked.replace("名<cursor>", "名: 'x'"));
        check_binding(&mut h, &applied, offset, 0).await;
    }
}

#[tokio::test]
async fn named_completion_uses_remaining_partial_parameters() {
    let mut h = Harness::start(&[("lib.php", LIBRARY), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for (source, expected) in [
        (
            r"$partial = \Demo\deliver(message: 'x', priority: ?, urgent: ?); $partial(<cursor>);",
            vec!["priority:", "urgent:"],
        ),
        (
            r"$partial = \Demo\deliver(urgent: ?, priority: ?, message: 'x'); $partial(true, <cursor>);",
            vec!["priority:"],
        ),
        (
            r"$partial = \Demo\deliver(message: 'x', priority: ?, urgent: ?); $again = $partial(priority: ?, urgent: true); $again(<cursor>);",
            vec!["priority:"],
        ),
        (
            r"function run(bool $pick) { $partial = $pick ? \Demo\deliver(message: '', priority: ?, urgent: false) : \Demo\deliver(message: '', priority: 1, urgent: ?); $partial(<cursor>); }",
            vec![],
        ),
    ] {
        let (_, items) = h.complete_marked(&format!("<?php {source}")).await;
        assert_eq!(named_labels(&items), expected, "{source}: {items:?}");
    }
}

const LABELS: &str = "<?php
function labelTarget(string $prefix = '', int $precision = 0): void {}
function prefixValue(): string { return ''; }
class PrefixA { public function send(string $prefix = '', int $precision = 0): void {} }
";

#[tokio::test]
async fn named_label_completion_offers_only_labels_inside_a_label() {
    let mut h = Harness::start(&[("lib.php", LABELS), ("a.php", "<?php")]).await;
    h.open("a.php", "<?php").await;
    for marked in ["<?php labelTarget(pre<cursor>fix: 'x');", "<?php labelTarget(prefix<cursor>: 'x');"] {
        let (source, items) = h.complete_marked(marked).await;
        assert!(labels(&items).iter().all(|label| ["prefix:", "precision:"].contains(label)), "{items:?}");
        assert_eq!(apply(&source, find(&items, "prefix:"), "").0, source);
    }
    for marked in ["<?php labelTarget(pr<cursor>);", "<?php labelTarget(<cursor>);"] {
        let (source, items) = h.complete_marked(marked).await;
        assert!(labels(&items).iter().any(|label| !label.ends_with(':')), "{items:?}");
        assert_eq!(apply(&source, find(&items, "prefix:"), "'x'").0, "<?php labelTarget(prefix: 'x');");
    }
    let (_, items) = h.complete_marked("<?php labelTarget(prefix: pre<cursor>);").await;
    assert!(labels(&items).contains(&"prefixValue") && named_labels(&items).is_empty(), "{items:?}");
    for marked in [
        "<?php unknownTarget(prefix<cursor>: 'x');",
        "<?php function test($object) { $object->unknown(prefix<cursor>: 'x'); }",
        "<?php function test(PrefixA|Missing $object) { $object->send(prefix<cursor>: 'x'); }",
        "<?php function test(array $values) { labelTarget(...$values, pre<cursor>fix: 'x'); }",
    ] {
        let (_, items) = h.complete_marked(marked).await;
        assert!(items.is_empty(), "{marked}: {items:?}");
    }
}
