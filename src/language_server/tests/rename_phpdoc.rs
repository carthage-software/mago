use super::harness::Harness;
use super::references::{apply, check_rename, check_renames, rename_at};

async fn rename_class(declaration: &str, source: &str, expected: &str) {
    let declared = declaration.replace("OldName", "NewName");
    check_renames(&[("a.php", declaration), ("b.php", source)], &["OldName"], "NewName", &[&declared, expected]).await;
}

async fn refuse_class_rename(declaration: &str, source: &str) {
    let mut h = Harness::start(&[("a.php", declaration), ("b.php", source)]).await;
    assert!(rename_at(&mut h, "a.php", declaration, "OldName", "NewName").await.is_err(), "{source}");
}

#[tokio::test]
async fn class_rename_phpdoc_updates_types_without_changing_keys_literals_or_prose() {
    let source = r#"<?php
namespace Lib;
class OldName {}
/**
 * OldName appears in this description.
 * @param array{OldName: list<OldName>, label: 'OldName'} $items
 * @return class-string<OldName>
 */
function inspect($items): string { return OldName::class; }
"#;

    check_rename(
        source,
        &["OldName {}"],
        "NewName",
        &source
            .replace("class OldName", "class NewName")
            .replace("list<OldName>", "list<NewName>")
            .replace("class-string<OldName>", "class-string<NewName>")
            .replace("OldName::class", "NewName::class"),
    )
    .await;
}

#[tokio::test]
async fn class_rename_phpdoc_updates_doc_only_qualified_references_at_absolute_spans() {
    let declaration = "<?php namespace Lib; class OldName {}";
    let source = r#"<?php
namespace App;
use Lib as Types;
$label = 'é😀'; /** @var \Lib\OldName|null $value */ $value = null;
/** @return list<Types\OldName> */
function items(): array { return []; }
namespace Other;
/** @return OldName|null */
function unrelated() { return null; }
"#;

    rename_class(
        declaration,
        source,
        &source.replace("\\Lib\\OldName", "\\Lib\\NewName").replace("Types\\OldName", "Types\\NewName"),
    )
    .await;
}

#[tokio::test]
async fn class_rename_phpdoc_updates_implicit_imports_and_their_types_together() {
    let declaration = "<?php namespace Lib; class OldName {}";
    let source = "<?php namespace App; use Lib\\OldName; /** @var OldName $value */ $value = new OldName();";

    rename_class(declaration, source, &source.replace("OldName", "NewName")).await;
}

#[tokio::test]
async fn class_rename_phpdoc_preserves_explicit_aliases() {
    let declaration = "<?php namespace Lib; class OldName {}";
    for alias in ["Stable", "OldName"] {
        let source = format!(
            "<?php namespace App; use Lib\\OldName as {alias}; /** @var {alias} $value */ $value = new {alias}();"
        );

        rename_class(declaration, &source, &source.replace("Lib\\OldName", "Lib\\NewName")).await;
    }
}

#[tokio::test]
async fn class_rename_phpdoc_updates_import_type_source_classes() {
    let declaration = "<?php namespace Lib; /** @phpstan-type Payload array{value: int} */ class OldName {}";
    let source = r#"<?php
namespace App;
/** @phpstan-import-type Payload from \Lib\OldName as LocalPayload */
class Consumer {
    /** @return LocalPayload */
    public function value(): array { return ['value' => 1]; }
}
"#;

    rename_class(declaration, source, &source.replace("\\Lib\\OldName", "\\Lib\\NewName")).await;
}

#[tokio::test]
async fn class_rename_phpdoc_preserves_template_and_type_alias_bindings() {
    let declaration = "<?php namespace Lib; class OldName {}";
    for body in [
        "/** @template OldName */ class Box { /** @param OldName $value */ public function take($value): void {} }",
        "/**\n * @template OldName\n * @param OldName $value\n */ function take($value): void {}",
        "/** @phpstan-type OldName int */ class Box { /** @return OldName */ public function value(): int { return 1; } }",
        "/** @phpstan-type Value int */ class Source {} /** @phpstan-import-type Value from Source as OldName */ class Box { /** @return OldName */ public function value(): int { return 1; } }",
    ] {
        let source = format!("<?php namespace Lib; {body}");

        rename_class(declaration, &source, &source).await;
    }
}

#[tokio::test]
async fn class_rename_phpdoc_declines_retargeting_a_namespace_prefix() {
    let declaration = "<?php namespace Lib; class OldName {}";
    let child = "<?php namespace Lib\\OldName; class Child {}";
    let source = "<?php namespace App; use Lib\\OldName as Prefix; /** @return Prefix\\Child|null */ function child() { return null; }";
    let mut h = Harness::start(&[("a.php", declaration), ("b.php", source), ("child.php", child)]).await;
    assert!(rename_at(&mut h, "a.php", declaration, "OldName", "NewName").await.is_err());
}

#[tokio::test]
async fn class_rename_phpdoc_declines_capture_by_a_template_or_type_alias() {
    let declaration = "<?php namespace Lib; class OldName {}";
    for body in [
        "/**\n * @template NewName\n * @param OldName $value\n */ function take($value): void {}",
        "/** @phpstan-type NewName int */ class Box { /** @param OldName $value */ public function take($value): void {} }",
    ] {
        let source = format!("<?php namespace Lib; {body}");
        refuse_class_rename(declaration, &source).await;
    }
}

#[tokio::test]
async fn class_rename_phpdoc_declines_capture_of_a_proposed_class_name() {
    let declaration = "<?php namespace Lib; class OldName {}";
    let source = "<?php namespace App; /** @return \\Lib\\NewName|null */ function value() { return null; }";
    refuse_class_rename(declaration, source).await;
}

#[tokio::test]
async fn class_rename_phpdoc_keeps_ambiguous_template_bounds_safe() {
    let declaration = "<?php class OldName {}";
    refuse_class_rename(declaration, "<?php /** @template OldName of OldName */ class Box {}").await;
    let source = "<?php /** @template Unrelated of Unrelated */ class Box {}";
    rename_class(declaration, source, source).await;
}

#[tokio::test]
async fn class_rename_phpdoc_declines_ambiguous_magic_method_templates() {
    let declaration = "<?php namespace Lib; class OldName {}";
    let consumer =
        |template| format!("<?php namespace Lib; /** @method OldName make<{template}>() */ class Consumer {{}}");
    refuse_class_rename(declaration, &consumer("OldName")).await;
    refuse_class_rename(declaration, &consumer("NewName")).await;
    let source = consumer("Unrelated");
    rename_class(declaration, &source, &source.replace("@method OldName", "@method NewName")).await;
}

#[tokio::test]
async fn class_rename_phpdoc_keeps_template_types_separate_from_class_names() {
    let declaration = "<?php namespace Lib; /** @phpstan-type Payload int */ class OldName { const VALUE = 1; }";
    let source = r#"<?php
namespace App;
use Lib\OldName;
/**
 * @phpstan-import-type Payload from OldName as LocalPayload
 * @template OldName
 * @method OldName::VALUE magic()
 */
class Container {
    /** @return OldName */
    public function template_value() {}
    /** @return OldName::VALUE */
    public function constant_value() {}
    /** @return LocalPayload */
    public function payload() {}
}
/** @return OldName */
function sibling() {}
"#;

    rename_class(
        declaration,
        source,
        &source
            .replace("Lib\\OldName", "Lib\\NewName")
            .replace("from OldName", "from NewName")
            .replace("OldName::VALUE", "NewName::VALUE")
            .replace("@return OldName */\nfunction sibling", "@return NewName */\nfunction sibling"),
    )
    .await;
}

#[tokio::test]
async fn class_rename_phpdoc_respects_plain_alias_contexts_across_classes_and_namespaces() {
    assert_alias_contexts("/** @phpstan-type OldName int */ class Origin {}").await;
}

#[tokio::test]
async fn class_rename_phpdoc_respects_imported_alias_contexts_across_classes_and_namespaces() {
    assert_alias_contexts(
        "/** @phpstan-type Value int */ class Source {} /** @phpstan-import-type Value from Source as OldName */ class Origin {}",
    )
    .await;
}

async fn assert_alias_contexts(definition: &str) {
    let declaration = "<?php namespace Lib; class OldName {}";
    for namespace in ["", "namespace Second;"] {
        let source = format!(
            r#"<?php
namespace First;
{definition}
{namespace}
use Lib\OldName;
/** @property OldName $virtual */
class Consumer {{
    /** @var OldName */
    public $value;
    /** @return OldName */
    public function value() {{ return 1; }}
}}
/** @var OldName|null $value */
$value = null;
/** @return OldName */
function global_value() {{ return 1; }}
"#
        );
        let expected = source
            .replace("Lib\\OldName", "Lib\\NewName")
            .replace("@property OldName", "@property NewName")
            .replace("@var OldName", "@var NewName")
            .replace("@return OldName", "@return NewName");
        rename_class(declaration, &source, &expected).await;
    }
}

#[tokio::test]
async fn class_rename_phpdoc_follows_links_but_not_prose() {
    let source = r"<?php
namespace Lib;
class OldName {}
/**
 * Like {@see OldName::run()}, {@link \Lib\OldName} and {@see OldName}, not {@see OldName()} or {@see https://a.b/OldName}.
 * An `unclosed code span about OldName
 *
 * @api OldName is public
 * @link https://example.com/OldName OldName manual
 * @mago-expect analysis:some-code(OldName)
 * @author OldName
 * @see OldName
 * @see OldName.php
 * @see NewName which does not exist
 * @covers OldName::run
 * @dataProvider OldName::rows
 * @dataProvider oldName
 * @param OldName $value
 */
function inspect($value): void {}
";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let edit = rename_at(&mut h, "a.php", source, "OldName {}", "NewName").await.unwrap();
    let mut expected = source.to_owned();
    for (old, new) in [
        ("class OldName", "class NewName"),
        ("{@see OldName::run", "{@see NewName::run"),
        ("{@link \\Lib\\OldName", "{@link \\Lib\\NewName"),
        ("{@see OldName}", "{@see NewName}"),
        ("@see OldName\n", "@see NewName\n"),
        ("@covers OldName", "@covers NewName"),
        ("@dataProvider OldName::", "@dataProvider NewName::"),
        ("@param OldName", "@param NewName"),
    ] {
        assert_eq!(expected.matches(old).count(), 1, "{old}");
        expected = expected.replace(old, new);
    }
    assert_eq!(apply(source, &edit["changes"][h.url("a.php")]), expected);
}

#[tokio::test]
async fn class_rename_phpdoc_declines_only_for_unread_tags_that_name_the_class() {
    for (annotation, renames) in [
        ("@custom metadata\n * @param OldName $value", true),
        ("@param array{ $other\n * @param OldName $value", true),
        ("@custom OldName\n * @param OldName $value", false),
        ("@param OldName $value\n * @return array{value: OldName", false),
        ("@OldName(\"annotation\")", false),
        ("@Other(target=OldName::class)", false),
        ("```\n * @param OldName $value", false),
    ] {
        let source =
            format!("<?php namespace Lib; class OldName {{}} /**\n * {annotation}\n */ function f($value) {{}}");
        let mut h = Harness::start(&[("a.php", &source)]).await;
        let edit = rename_at(&mut h, "a.php", &source, "OldName {}", "NewName").await;
        assert_eq!(edit.is_ok(), renames, "{annotation}: {edit:?}");
        if let Ok(edit) = edit {
            assert_eq!(apply(&source, &edit["changes"][h.url("a.php")]), source.replace("OldName", "NewName"));
        }
    }
}

#[tokio::test]
async fn alias_rename_phpdoc_follows_links() {
    let source =
        "<?php use Lib\\Thing as Old; /** {@see Old::run()}, {@see NewName} @link https://a.b/Old */ new Old();";

    check_renames(
        &[("a.php", source), ("lib.php", "<?php namespace Lib; class Thing {}")],
        &["Old;"],
        "NewName",
        &[
            &source
                .replace("as Old", "as NewName")
                .replace("{@see Old:", "{@see NewName:")
                .replace("new Old", "new NewName"),
            "<?php namespace Lib; class Thing {}",
        ],
    )
    .await;
}
