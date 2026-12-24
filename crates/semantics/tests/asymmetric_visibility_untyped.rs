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
        .filter(|message| message.contains("with asymmetric visibility must have a type hint"))
        .count()
}

const REJECTED: [&str; 20] = [
    "<?php class A { public private(set) $x; }",
    "<?php class A { public protected(set) $x; }",
    "<?php class A { private(set) $x; }",
    "<?php class A { public public(set) $x; }",
    "<?php class A { public(set) $x; }",
    "<?php class A { private(set) public $x; }",
    "<?php class A { public PRIVATE(SET) $x; }",
    "<?php class A { public private(set) $x = 1; }",
    "<?php class A { final public private(set) $x; }",
    "<?php class A { public private(set) $a, $b; }",
    "<?php class A { public private(set) $x { get => 1; } }",
    "<?php class A { public private(set) $x { set => $value; } }",
    "<?php abstract class A { abstract public private(set) $x { get; } }",
    "<?php trait T { public private(set) $x; }",
    "<?php $a = new class { public private(set) $x; };",
    "<?php class A { public function __construct(public private(set) $x) {} }",
    "<?php class A { public function __construct(private(set) $x) {} }",
    "<?php class A { public function __construct(protected(set) $x = null) {} }",
    "<?php class A { public function __construct(int $a, public private(set) $x) {} }",
    "<?php trait T { public function __construct(public private(set) $x) {} }",
];

#[test]
fn untyped_property_with_asymmetric_visibility_is_rejected() {
    for source in REJECTED {
        assert_eq!(count_untyped(source, PHPVersion::PHP84), 1, "{source}");
        assert_eq!(count_untyped(source, PHPVersion::PHP85), 1, "{source}");
    }
}

#[test]
fn untyped_property_with_asymmetric_visibility_is_not_reported_before_php_8_4() {
    for source in REJECTED {
        assert_eq!(count_untyped(source, PHPVersion::PHP83), 0, "{source}");
    }
}

#[test]
fn each_untyped_promoted_property_is_rejected() {
    assert_eq!(
        count_untyped(
            "<?php class A { public function __construct(public private(set) $x, public private(set) $y) {} }",
            PHPVersion::PHP85
        ),
        2
    );
}

#[test]
fn untyped_static_property_with_asymmetric_visibility_is_rejected_from_php_8_5() {
    let source = "<?php class A { public static private(set) $x; }";

    assert_eq!(count_untyped(source, PHPVersion::PHP84), 0);
    assert_eq!(semantics_messages(source, PHPVersion::PHP84).len(), 1);
    assert_eq!(count_untyped(source, PHPVersion::PHP85), 1);
}

#[test]
fn other_errors_reported_first_by_php_are_not_reported_again() {
    for source in [
        "<?php class A { public private(set) readonly $x; }",
        "<?php readonly class A { public private(set) $x; }",
        "<?php class A { public function __construct(public private(set) ...$x) {} }",
        "<?php class A { public function f(public private(set) $x) {} }",
        "<?php abstract class A { abstract public function __construct(public private(set) $x); }",
        "<?php interface I { public function __construct(public private(set) $x); }",
        "<?php abstract class A { abstract public function __construct(public private(set) $x) {} }",
        "<?php interface I { public function __construct(public private(set) $x) {} }",
        "<?php class A { public function __construct(public private(set) $x); }",
    ] {
        assert!(!semantics_messages(source, PHPVersion::PHP85).is_empty(), "{source}");
        assert_eq!(count_untyped(source, PHPVersion::PHP85), 0, "{source}");
    }
}

#[test]
fn untyped_readonly_promoted_property_is_not_reported_as_asymmetric() {
    assert_eq!(
        count_untyped(
            "<?php class A { public function __construct(public private(set) readonly $x) {} }",
            PHPVersion::PHP85
        ),
        0
    );
}

#[test]
fn typed_or_symmetric_properties_are_accepted() {
    for source in [
        "<?php class A { public private(set) int $x = 0; }",
        "<?php class A { public protected(set) mixed $x; }",
        "<?php class A { public function __construct(public private(set) int $x) {} }",
        "<?php class A { public $x; private $y; }",
        "<?php class A { public function __construct(public $x) {} }",
    ] {
        assert_eq!(semantics_messages(source, PHPVersion::PHP85), Vec::<String>::new(), "{source}");
    }
}
