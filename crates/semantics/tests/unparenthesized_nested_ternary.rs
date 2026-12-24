use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn has_semantics_issue(source: &str, version: PHPVersion) -> bool {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(version).check(&file, program, &names);

    issues.iter().any(|issue| issue.code.as_deref() == Some("semantics"))
}

#[test]
fn unparenthesized_nested_ternary_is_rejected_on_php_8_0() {
    for source in ["<?php $x = 1 ? 2 : 3 ? 4 : 5;", "<?php $x = 1 ? 2 : 3 ?: 5;", "<?php $x = 1 ?: 3 ? 4 : 5;"] {
        assert!(has_semantics_issue(source, PHPVersion::new(8, 0, 0)), "{source:?}");
    }
}

#[test]
fn unparenthesized_nested_ternary_is_allowed_before_php_8_0() {
    assert!(!has_semantics_issue("<?php $x = 1 ? 2 : 3 ? 4 : 5;", PHPVersion::new(7, 4, 0)));
}

#[test]
fn nested_short_ternary_and_parenthesized_ternary_are_allowed() {
    for source in
        ["<?php $x = 1 ?: 3 ?: 5;", "<?php $x = (1 ? 2 : 3) ? 4 : 5; $y = 1 ? 2 : (3 ? 4 : 5); $z = 1 ? 2 ? 3 : 4 : 5;"]
    {
        assert!(!has_semantics_issue(source, PHPVersion::new(8, 0, 0)), "{source:?}");
    }
}

#[test]
fn unparenthesized_nested_ternary_in_constant_expressions_is_allowed() {
    let source = "<?php const X = 1 ? 2 : 3 ? 4 : 5; class K { const A = 1 ? 2 : 3 ? 4 : 5; public $p = 1 ? 2 : 3 ? 4 : 5; } function f($p = 1 ? 2 : 3 ? 4 : 5) { static $s = 1 ? 2 : 3 ? 4 : 5; } #[A(1 ? 2 : 3 ? 4 : 5)] function g() {} enum E: int { case A = 1 ? 2 : 3 ? 4 : 5; }";

    assert!(!has_semantics_issue(source, PHPVersion::new(8, 1, 0)));
    assert!(!has_semantics_issue("<?php $f = function ($p = 1 ? 2 : 3 ? 4 : 5) {};", PHPVersion::new(8, 1, 0)));
}

#[test]
fn unparenthesized_nested_ternary_in_function_bodies_is_rejected() {
    for source in [
        "<?php $f = fn() => 1 ? 2 : 3 ? 4 : 5;",
        "<?php class K { const A = 1; public function m() { return 1 ? 2 : 3 ? 4 : 5; } }",
    ] {
        assert!(has_semantics_issue(source, PHPVersion::new(8, 0, 0)), "{source:?}");
    }

    assert!(has_semantics_issue(
        "<?php const F = static function () { return 1 ? 2 : 3 ? 4 : 5; };",
        PHPVersion::new(8, 5, 0)
    ));
}

#[test]
fn unparenthesized_nested_ternary_after_constant_expressions_is_rejected() {
    for source in [
        "<?php #[A] function f() { return 1 ? 2 : 3 ? 4 : 5; }",
        "<?php function f() { static $s = 1; return 1 ? 2 : 3 ? 4 : 5; }",
        "<?php const X = 1; $x = 1 ? 2 : 3 ? 4 : 5;",
        "<?php class K { public $p = 1; public function m() { return 1 ? 2 : 3 ? 4 : 5; } }",
        "<?php function f($p = 1) { return 1 ? 2 : 3 ? 4 : 5; }",
        "<?php enum E: int { case A = 1; public function m() { return 1 ? 2 : 3 ? 4 : 5; } }",
    ] {
        assert!(has_semantics_issue(source, PHPVersion::new(8, 1, 0)), "{source:?}");
    }
}

#[test]
fn unparenthesized_nested_ternary_after_closure_in_constant_expression_is_allowed() {
    for source in [
        "<?php const X = [static function () {}, 1 ? 2 : 3 ? 4 : 5];",
        "<?php const X = [static function () { $f = fn () => 1; }, 1 ? 2 : 3 ? 4 : 5];",
    ] {
        assert!(!has_semantics_issue(source, PHPVersion::new(8, 5, 0)), "{source:?}");
    }
}
