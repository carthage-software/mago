use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn semantics_messages(source: &str) -> Vec<String> {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(PHPVersion::PHP84).check(&file, program, &names);

    issues
        .iter()
        .filter(|issue| issue.code.as_deref() == Some("semantics"))
        .map(|issue| issue.message.to_string())
        .collect()
}

#[test]
fn promoted_hooked_readonly_property_is_rejected() {
    for (source, expected) in [
        ("class A { public function __construct(public readonly int $x { get => 1; }) {} }", "A::$x"),
        ("class A { public function __construct(readonly int $x { get => 1; }) {} }", "A::$x"),
        ("class A { public function __construct(public readonly $x { get => 1; }) {} }", "A::$x"),
        ("class A { public function __construct(public readonly int $x { set => $value; }) {} }", "A::$x"),
        ("class A { public function __construct(protected readonly int $x { get => $this->x; }) {} }", "A::$x"),
        ("class A { public function __CONSTRUCT(public readonly int $x { get => $this->x; }) {} }", "A::$x"),
        (
            "class A { public function __construct(public private(set) readonly int $x { get => $this->x; }) {} }",
            "A::$x",
        ),
        ("readonly class A { public function __construct(public readonly int $x { get => $this->x; }) {} }", "A::$x"),
        ("readonly class A { public function __construct(public int $x { get => $this->x; }) {} }", "A::$x"),
        ("trait T { public function __construct(public readonly int $x { get => $this->x; }) {} }", "T::$x"),
        (
            "$a = new class(1) { public function __construct(public readonly int $x { get => $this->x; }) {} };",
            "class@anonymous::$x",
        ),
    ] {
        assert_eq!(
            semantics_messages(&format!("<?php {source}")),
            [format!("Hooked property `{expected}` cannot be readonly.")],
            "{source}"
        );
    }
}

#[test]
fn promoted_property_that_is_not_both_hooked_and_readonly_is_accepted() {
    for source in [
        "class A { public function __construct(public int $x { get => $this->x; }) {} }",
        "class A { public function __construct(public readonly int $x) {} }",
    ] {
        assert!(semantics_messages(&format!("<?php {source}")).is_empty(), "{source}");
    }
}

#[test]
fn hooked_property_outside_these_rules_is_reported_once() {
    assert_eq!(
        semantics_messages("<?php class A { public function f(public readonly int $x { get => 1; }) {} }"),
        ["Promoted properties are not allowed outside of constructors."]
    );
    assert_eq!(
        semantics_messages("<?php interface I { public int $x = 1 { get; } }"),
        ["Interface virtual property `I::$x` cannot have a default value."]
    );
}

#[test]
fn virtual_hooked_property_with_default_value_is_rejected() {
    for (source, expected) in [
        ("class A { public int $x = 1 { get => 2; } }", "A::$x"),
        ("class A { public $x = 1 { get => 2; } }", "A::$x"),
        ("class A { public $x = 1 { get => 2; set { echo $value; } } }", "A::$x"),
        ("class A { public int $x = 1 { set { echo $value; } } }", "A::$x"),
        ("class A { public ?int $x = null { get => 2; } }", "A::$x"),
        ("class A { public $x = null { get => 2; } }", "A::$x"),
        ("class A { public int $x = 1 { get { return (fn () => $this->x)(); } } }", "A::$x"),
        ("class A { public int $x = 1 { GET => 2; } }", "A::$x"),
        ("abstract class A { abstract public int $x = 1 { get; } }", "A::$x"),
        ("trait T { public int $x = 1 { get => 2; } }", "T::$x"),
        ("$a = new class { public int $x = 1 { get => 2; } };", "class@anonymous::$x"),
    ] {
        assert_eq!(
            semantics_messages(&format!("<?php {source}")),
            [format!("Cannot specify default value for virtual hooked property `{expected}`.")],
            "{source}"
        );
    }
}

#[test]
fn backed_or_default_free_hooked_property_is_accepted() {
    for source in [
        "class A { public $x = 1 { get => $this->x; set { $this->x = $value; } } }",
        "class A { public $x = 1 { get => 2; set => $value; } }",
        "class A { public int $x = 1 { get => 2; set => $value; } }",
        "class A { public int $x = 1 { get => $this->x; } }",
        "class A { public int $x = 1 { get => $this->{'x'}; } }",
        "class A { public $x { get => 2; } }",
        "class A { public int $x { get => 2; } }",
        "class B { public int $x = 0; } class A extends B { public int $x = 1 { get => 2; } }",
    ] {
        assert!(semantics_messages(&format!("<?php {source}")).is_empty(), "{source}");
    }
}
