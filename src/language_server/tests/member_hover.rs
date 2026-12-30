use serde_json::json;

use super::harness::Harness;

#[tokio::test]
async fn hover_on_member_declarations_uses_exact_names_and_signatures() {
    let source = "<?php class Café { public static int $count = 1; protected const LIMIT = 10; public function greet(string $name): string { return $name; } public function __construct(public string $title) {} } enum Status { case Ready; }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (name, expected) in [
        ("$count", "Café\n\npublic static int $count"),
        ("LIMIT", "Café\n\nprotected const LIMIT"),
        ("greet", "Café\n\npublic function greet(string $name): string"),
        ("$title", "Café\n\npublic string $title"),
        ("Ready", "Status\n\ncase Ready"),
    ] {
        let byte = source.find(name).unwrap();
        let column = source[..byte].encode_utf16().count() as u32;
        let hover = h.at("textDocument/hover", "a.php", 0, column + 1).await;
        assert!(hover["contents"]["value"].as_str().is_some_and(|text| text.contains(expected)), "{name}: {hover}");
        assert_eq!(hover["range"]["start"]["character"], column);
        assert_eq!(hover["range"]["end"]["character"], column + name.encode_utf16().count() as u32);
    }
    // Synthetic enum methods span the enum body but must not claim its whitespace.
    let byte = source.find("{ case").unwrap() + 1;
    let column = source[..byte].encode_utf16().count() as u32;
    assert!(h.at("textDocument/hover", "a.php", 0, column).await.is_null());
}

#[tokio::test]
async fn markdown_hover_separates_namespace_and_preserves_declared_names() {
    let source = r"<?php
namespace App\Domain;
interface Zoo {}
interface Alpha {}
abstract class ParentType {}
final class Invoice extends ParentType implements Zoo, Alpha {}
readonly class Value {}
interface Child extends Zoo, Alpha {}
";
    let mut h = Harness::start_as(
        &[("a.php", source)],
        json!({"textDocument":{"hover":{"contentFormat":["markdown", "plaintext"]}}}),
    )
    .await;
    for (line, name, declaration) in [
        (4, "ParentType", "abstract class ParentType"),
        (5, "Invoice", "final class Invoice extends ParentType implements Alpha, Zoo"),
        (6, "Value", "readonly class Value"),
        (7, "Child", "interface Child extends Alpha, Zoo"),
    ] {
        let column = source.lines().nth(line).unwrap().find(name).unwrap() as u32;
        let hover = h.at("textDocument/hover", "a.php", line as u32, column).await;
        assert_eq!(hover["contents"]["kind"], "markdown");
        assert_eq!(hover["contents"]["value"], format!("`App\\Domain`\n\n```php\n{declaration}\n```"));
        assert_eq!(hover["range"]["start"]["character"], column);
        assert_eq!(hover["range"]["end"]["character"], column + name.len() as u32);
    }
}

#[tokio::test]
async fn hover_respects_plaintext_preference_and_keeps_member_context() {
    let source = "<?php\nnamespace App;\nclass Item {}\nclass Service { final public static function Find(Item $item): Item { return $item; } }\nService::find(new Item());\n";
    let mut h = Harness::start_as(
        &[("a.php", source)],
        json!({"textDocument":{"hover":{"contentFormat":["plaintext", "markdown"]}}}),
    )
    .await;
    let hover = h.at("textDocument/hover", "a.php", 4, 11).await;
    assert_eq!(hover["contents"]["kind"], "plaintext");
    assert_eq!(hover["contents"]["value"], "App\\Service\n\nfinal public static function Find(Item $item): Item");
}

#[tokio::test]
async fn hover_docs_keep_paragraphs_tags_and_the_declaring_source() {
    let source = r"<?php
namespace App;
/** Handles **invoices**.
 *
 * Keep each invoice's history.
 */
#[\AllowDynamicProperties]
class ParentType {
    /** The current invoice. */
    #[Unknown([1, 2])]
    public ?string $invoice;
    /** Sends an invoice.
     *
     * @param string $name The name.
     * @return string The result.
     */
    public function send(string $name = 'invoice'): string { return $name; }
    /** Retry count. */
    public const RETRIES = 3;
}
class Child extends ParentType {}
(new Child())->send();
/** The state. */
enum State { /** Ready to send. */ case Ready; }
/** A helper. */
function helper(int $count = 1 + 2): int { return $count; }
/** The limit. */
const LIMIT = 3;
";
    let mut h = Harness::start_markdown(&[("a.php", source)]).await;
    for (name, docs) in [
        ("ParentType {", "Handles **invoices**.\n\nKeep each invoice's history."),
        ("$invoice;", "The current invoice."),
        ("RETRIES =", "Retry count."),
        ("Ready;", "Ready to send."),
        ("helper(int", "A helper."),
        ("LIMIT =", "The limit."),
    ] {
        assert!(h.hover_text(source, name).await.ends_with(docs), "{name}");
    }
    let declaration = h.hover(source, "send(string").await;
    let call = h.hover(source, "send();").await;
    assert_eq!(declaration["contents"], call["contents"]);
    assert_eq!(
        call["contents"]["value"],
        "`App\\ParentType`\n\n```php\npublic function send(string $name = 'invoice'): string\n```\n\n---\n\nSends an invoice.\n\n**Parameter** `$name` `string` The name.\n\n**Returns** `string` The result."
    );
    assert!(h.hover_text(source, "helper(int").await.contains("function helper(int $count = 1 + 2): int"));
}

#[tokio::test]
async fn hover_docs_follow_buffer_changes_without_borrowing_unattached_comments() {
    let source = "<?php\n/** First docs. */\nclass Target {}\n/** Unattached docs. */\nconst OTHER = '/** Fake docs. */';\nclass Bare {}\nstrlen('x');\n";
    let mut h = Harness::start(&[("a.php", source)]).await;
    h.open("a.php", source).await;
    assert_eq!(h.hover_text(source, "Target {}").await, "class Target\n\nFirst docs.");
    let changed = source.replace("First docs.", "Fresh docs.");
    h.change("a.php", &changed, 2).await;
    assert_eq!(h.hover_text(&changed, "Target {}").await, "class Target\n\nFresh docs.");
    assert_eq!(h.hover_text(&changed, "Bare {}").await, "class Bare");
    let builtin = h.hover(&changed, "strlen(").await;
    assert!(builtin["contents"]["value"].as_str().unwrap().starts_with("function strlen("));
}

#[tokio::test]
async fn hover_grouped_constants_and_properties_share_their_declaration_docs() {
    let source = r"<?php
/** Global values. */
const GLOBAL_FIRST = [1, [2, 3]], GLOBAL_SECOND = [];
class ParentType {
    /** Class values. */
    public const array CLASS_FIRST = [1, [2, 3]], CLASS_SECOND = [];
    /** Property values. */
    public array $first = [1, [2, 3]], $second = [];
    /** Unset values. */
    public int $third, $fourth;
    public int $bare = 0;
}
class Child extends ParentType {}
echo GLOBAL_SECOND;
echo Child::CLASS_SECOND;
$object = new Child();
echo $object->second;
";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (marker, docs) in [
        ("GLOBAL_SECOND =", "Global values."),
        ("GLOBAL_SECOND;", "Global values."),
        ("CLASS_SECOND =", "Class values."),
        ("CLASS_SECOND;", "Class values."),
        ("$second =", "Property values."),
        ("second;", "Property values."),
        ("$fourth;", "Unset values."),
    ] {
        assert!(h.hover_text(source, marker).await.ends_with(docs), "{marker}");
    }
    assert_eq!(h.hover_text(source, "$bare =").await, "ParentType\n\npublic int $bare");
}

#[tokio::test]
async fn hover_defaults_cannot_close_the_php_fence() {
    let source = "<?php function sample(string $text = '\n```\nvalue\n```\n'): string { return $text; }";
    let mut h = Harness::start_markdown(&[("a.php", source)]).await;
    assert_eq!(
        h.hover_text(source, "sample(").await,
        "````php\nfunction sample(\n    string $text = '\n```\nvalue\n```\n'\n): string\n````"
    );
}

#[tokio::test]
async fn hover_content_property_keeps_its_write_visibility() {
    let source = "<?php class Article { public private(set) string $title = 'Draft'; }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    assert!(h.hover_text(source, "$title").await.contains("private(set)"));
}

#[tokio::test]
async fn hover_content_inherited_constant_keeps_its_declaring_owner() {
    let source = r"<?php
namespace Library { class ParentType { public const LIMIT = 3; } }
namespace App { class Child extends \Library\ParentType {} echo Child::LIMIT; }
";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let text = h.hover_text(source, "LIMIT;").await;
    assert!(text.contains("Library\\ParentType") && text.contains("const LIMIT"), "{text}");
    assert!(!text.contains("App\\Child"), "{text}");
}

#[tokio::test]
async fn hover_content_constants_keep_types_modifiers_and_values() {
    let source = "<?php const RETRIES = 3; class Limits { final public const int MAXIMUM = 10; }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (name, parts) in [("RETRIES", vec!["RETRIES", "3"]), ("MAXIMUM", vec!["final", "int", "MAXIMUM", "10"])] {
        let text = h.hover_text(source, name).await;
        assert!(parts.iter().all(|part| text.contains(part)), "{text}");
    }
}

#[tokio::test]
async fn hover_content_enum_keeps_its_backing_type_and_case_value() {
    let source = "<?php enum State: string { case Ready = 'ready'; }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    assert!(h.hover_text(source, "State:").await.contains("enum State: string"));
    assert!(h.hover_text(source, "Ready").await.contains("'ready'"));
}

#[tokio::test]
async fn hover_content_class_lists_only_declared_traits() {
    let source =
        "<?php trait Leaf {} trait Wrapper { use Leaf; } class Base { use Wrapper; } class Child extends Base {}";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let text = h.hover_text(source, "Base {").await;
    assert!(text.contains("use Wrapper;") && !text.contains("Leaf"), "{text}");
    let child = h.hover(source, "Child extends").await;
    assert!(!child["contents"]["value"].as_str().unwrap().contains("use "), "{child}");
}
#[tokio::test]
async fn hover_content_keeps_colliding_type_names_distinct() {
    let source = r"<?php
namespace A { class Result {} }
namespace B { class Result {} }
namespace App {
    use A\Result as First;
    use B\Result as Second;
    function combine(First $left, Second $right): First { return $left; }
    function identity(First $value): First { return $value; }
    class Holder { public First|Second $both; }
}
";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let hover = h.hover(source, "combine(").await;
    let text = hover["contents"]["value"].as_str().unwrap();
    for part in [r"\A\Result $left", r"\B\Result $right", r"): \A\Result"] {
        assert!(text.contains(part), "{hover}");
    }
    let text = h.hover_text(source, "$both;").await;
    assert!(text.contains(r"\A\Result") && text.contains(r"\B\Result"), "{text}");
    assert!(h.hover_text(source, "identity(").await.contains("function identity(Result $value): Result"));
}

#[tokio::test]
async fn hover_content_keeps_property_modifiers_without_inventing_a_readonly_setter() {
    let source = r"<?php
abstract class Item {
    private readonly string $name;
    final public string $fixed;
    abstract public string $label { get; set; }
    public string $number { final get => 'one'; }
}
";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (name, declaration) in [
        ("$name;", "private readonly string $name"),
        ("$fixed;", "final public string $fixed"),
        ("$label {", "abstract public string $label { get; set; }"),
        ("$number {", "public string $number { final get; }"),
    ] {
        let text = h.hover_text(source, name).await;
        assert!(text.ends_with(declaration), "{text}");
    }
}

#[tokio::test]
async fn hover_headers_keep_colliding_parent_interface_and_trait_names_distinct() {
    let source = r"<?php
namespace One { class Item {} interface Contract {} trait Helper {} }
namespace Two { interface Item {} interface Contract {} trait Helper {} }
namespace Three { trait Item {} }
namespace App {
    class Child extends \one\item implements \two\item { use \three\item; }
    interface Both extends \one\contract, \two\contract {}
    class UsesHelpers { use \one\helper, \two\helper; }
    class Item extends \one\item {}
    class Plain extends \one\item {}
}
";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (at, declaration) in [
        ("Child extends", "class Child extends \\One\\Item implements \\Two\\Item {\n    use \\Three\\Item;\n}"),
        ("Both extends", r"interface Both extends \One\Contract, \Two\Contract"),
        ("UsesHelpers {", "class UsesHelpers {\n    use \\One\\Helper, \\Two\\Helper;\n}"),
        ("Item extends", r"class Item extends \One\Item"),
        ("Plain extends", "class Plain extends Item"),
    ] {
        assert!(h.hover_text(source, at).await.ends_with(declaration), "{at}");
    }
}
