use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn semantics_messages(source: &str, version: PHPVersion) -> Vec<String> {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(version).check(&file, program, &names);

    issues
        .iter()
        .filter(|issue| issue.code.as_deref() == Some("semantics"))
        .map(|issue| issue.message.to_string())
        .collect()
}

fn count_untyped(source: &str, version: PHPVersion) -> usize {
    semantics_messages(source, version)
        .iter()
        .filter(|message| message.starts_with("Readonly property") && message.ends_with("must have a type hint."))
        .count()
}

#[test]
fn untyped_readonly_promoted_property_is_rejected() {
    for source in [
        "<?php class A { public function __construct(public readonly $x) {} }",
        "<?php class A { public function __construct(readonly public $x) {} }",
        "<?php class A { public function __construct(readonly $x) {} }",
        "<?php class A { public function __construct(protected readonly $x) {} }",
        "<?php class A { public function __construct(public readonly $x = null) {} }",
        "<?php class A { public function __construct(int $a, public readonly $x) {} }",
        "<?php class A { public function __CONSTRUCT(public readonly $x) {} }",
        "<?php trait T { public function __construct(public readonly $x) {} }",
        "<?php $a = new class (1) { public function __construct(public readonly $x) {} };",
    ] {
        assert_eq!(count_untyped(source, PHPVersion::PHP81), 1, "{source}");
        assert_eq!(count_untyped(source, PHPVersion::PHP85), 1, "{source}");
    }
}

#[test]
fn untyped_promoted_property_of_a_readonly_class_is_rejected() {
    for source in [
        "<?php readonly class A { public function __construct(public $x) {} }",
        "<?php final readonly class A { public function __construct(public $x) {} }",
        "<?php abstract readonly class A { public function __construct(private $x) {} }",
    ] {
        assert_eq!(count_untyped(source, PHPVersion::PHP82), 1, "{source}");
        assert_eq!(count_untyped(source, PHPVersion::PHP85), 1, "{source}");
    }

    let source = "<?php $a = new readonly class (1) { public function __construct(public $x) {} };";
    assert_eq!(count_untyped(source, PHPVersion::PHP83), 1);
    assert_eq!(count_untyped(source, PHPVersion::PHP85), 1);
}

#[test]
fn untyped_readonly_promoted_property_with_asymmetric_visibility_is_rejected() {
    for source in [
        "<?php class A { public function __construct(public private(set) readonly $x) {} }",
        "<?php readonly class A { public function __construct(public private(set) $x) {} }",
    ] {
        assert_eq!(count_untyped(source, PHPVersion::PHP85), 1, "{source}");
    }
}

#[test]
fn each_untyped_readonly_promoted_property_is_rejected() {
    assert_eq!(
        count_untyped(
            "<?php class A { public function __construct(public readonly $x, public readonly $y) {} }",
            PHPVersion::PHP85
        ),
        2
    );
    assert_eq!(
        count_untyped(
            "<?php readonly class A { public function __construct(public $x, public int $y, protected $z) {} }",
            PHPVersion::PHP85
        ),
        2
    );
}

#[test]
fn unsupported_readonly_reports_only_the_version() {
    assert_eq!(
        count_untyped("<?php class A { public function __construct(public readonly $x) {} }", PHPVersion::PHP80),
        0
    );

    let source = "<?php readonly class A { public function __construct(public $x) {} }";
    assert_eq!(semantics_messages(source, PHPVersion::PHP81).len(), 1);
    assert_eq!(count_untyped(source, PHPVersion::PHP81), 0);

    let source = "<?php $a = new readonly class (1) { public function __construct(public $x) {} };";
    assert_eq!(semantics_messages(source, PHPVersion::PHP82).len(), 1);
    assert_eq!(count_untyped(source, PHPVersion::PHP82), 0);
}

#[test]
fn other_errors_reported_first_by_php_are_not_reported_again() {
    for source in [
        "<?php class A { public function __construct(public readonly ...$x) {} }",
        "<?php class A { public function f(public readonly $x) {} }",
        "<?php class A { public function A(public readonly $x) {} }",
        "<?php $f = function (public readonly $x) {};",
        "<?php abstract class A { abstract public function __construct(public readonly $x); }",
        "<?php interface I { public function __construct(public readonly $x); }",
        "<?php interface I { public function __construct(public readonly $x) {} }",
        "<?php class A { public function __construct(public readonly $x); }",
        "<?php abstract class A { abstract public function __construct(public readonly $x) {} }",
        "<?php readonly class A { public function __construct(public $x { get => 1; }) {} }",
    ] {
        assert!(!semantics_messages(source, PHPVersion::PHP85).is_empty(), "{source}");
        assert_eq!(count_untyped(source, PHPVersion::PHP85), 0, "{source}");
    }
}

#[test]
fn typed_or_non_readonly_promoted_property_is_accepted() {
    for source in [
        "<?php class A { public function __construct(public readonly int $x) {} }",
        "<?php readonly class A { public function __construct(public int $x) {} }",
        "<?php readonly class A { public function __construct(public ?int $x = null) {} }",
        "<?php readonly class A { public function __construct($x) {} }",
        "<?php class A { public function __construct(public $x) {} }",
    ] {
        assert_eq!(semantics_messages(source, PHPVersion::PHP85), Vec::<String>::new(), "{source}");
    }
}
