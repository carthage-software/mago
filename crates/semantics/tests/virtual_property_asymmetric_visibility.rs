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
fn get_only_virtual_property_with_asymmetric_visibility_is_rejected() {
    for (source, expected) in [
        ("class A { public private(set) int $p { get => 1; } }", "A::$p"),
        ("class A { public protected(set) int $p { get => 1; } }", "A::$p"),
        ("class A { protected private(set) int $p { get => 1; } }", "A::$p"),
        ("class A { private(set) int $p { get => 1; } }", "A::$p"),
        ("class A { public private(set) int $p { GET => 1; } }", "A::$p"),
        ("class A { public private(set) int $p { get { return 1; } } }", "A::$p"),
        ("class A { public int $q = 1; public private(set) int $p { get => $this->q; } }", "A::$p"),
        ("class A { public private(set) int $P = 0; public private(set) int $p { get => $this->P; } }", "A::$p"),
        ("class A { public private(set) int $p { get => $this->{'q'}; } }", "A::$p"),
        ("class A { public private(set) int $p { get { return (fn() => $this->p)(); } } }", "A::$p"),
        (
            "class A { public private(set) int $p { get { $f = function () { return $this->p; }; return 1; } } }",
            "A::$p",
        ),
        ("class A { public private(set) int $p { get { function f() { return $this->p; } return 1; } } }", "A::$p"),
        ("class A { public private(set) int $p { get { $o = new stdClass(); return $o->p; } } }", "A::$p"),
        ("class A { public private(set) int $p { get { $name = 'this'; return $$name->p; } } }", "A::$p"),
        (
            "class A { public private(set) int $p { get { return (new class { public int $p = 1; public function f() { return $this->p; } })->f(); } } }",
            "A::$p",
        ),
        ("abstract class A { abstract public private(set) int $p { get; } }", "A::$p"),
        (
            "interface I { public int $p { get; } } class A implements I { public protected(set) int $p { get => 1; } }",
            "A::$p",
        ),
        ("trait T { public private(set) int $p { get => 1; } }", "T::$p"),
        ("$a = new class { public private(set) int $p { get => 1; } };", "class@anonymous::$p"),
    ] {
        assert_eq!(
            semantics_messages(&format!("<?php {source}")),
            [format!("Get-only virtual property `{expected}` must not specify asymmetric visibility.")],
            "{source}"
        );
    }
}

#[test]
fn set_only_virtual_property_with_asymmetric_visibility_is_rejected() {
    for source in [
        "class A { public private(set) int $p { set { echo $value; } } }",
        "class A { public protected(set) int $p { set { echo $value; } } }",
        "class A { public private(set) int $p { SET { echo $value; } } }",
    ] {
        assert_eq!(
            semantics_messages(&format!("<?php {source}")),
            ["Set-only virtual property `A::$p` must not specify asymmetric visibility."],
            "{source}"
        );
    }
}

#[test]
fn property_with_backed_or_symmetric_asymmetric_visibility_is_accepted() {
    for source in [
        "class A { public private(set) int $p { get => $this->p; } }",
        "class A { public private(set) ?int $p { get => $this?->p; } }",
        "class A { public private(set) int $p { get => $this->{'p'}; } }",
        "class A { public private(set) int $p { get => $this->{\"p\"}; } }",
        "class A { public private(set) int $p { get => ${'this'}->p; } }",
        "class A { public private(set) int $p { get => (new class($this->p) { public function __construct(public int $v) {} })->v; } }",
        "class A { public private(set) int $p { set { $this->p = $value; } } }",
        "class A { public private(set) int $p { set => $value; } }",
        "class A { public private(set) int $p { SET => $value; } }",
        "class A { public private(set) int $p { get => 1; set { echo $value; } } }",
        "abstract class A { abstract public private(set) int $p { get => 1; set; } }",
        "class A { public int $p { get => 1; } }",
        "class A { public public(set) int $p { get => 1; } }",
        "class A { public(set) int $p { get => 1; } }",
        "class A { protected protected(set) int $p { get => 1; } }",
        "class A { private private(set) int $p { get => 1; } }",
        "class B { public protected(set) int $p = 0; } class A extends B { public protected(set) int $p { get => 1; } }",
        "class B { public protected(set) int $p = 0; } $a = new class extends B { public protected(set) int $p { get => 1; } };",
        "interface I { public private(set) int $p { get; set; } }",
        "interface I { public protected(set) int $p { get; set; } }",
        "interface I { public public(set) int $p { get; } }",
    ] {
        assert!(semantics_messages(&format!("<?php {source}")).is_empty(), "{source}");
    }
}

#[test]
fn interface_virtual_property_with_asymmetric_visibility_is_reported_once() {
    for (source, kind) in [
        ("interface I { public private(set) int $p { get; } }", "Get-only"),
        ("interface I { public protected(set) int $p { get; } }", "Get-only"),
        ("interface J {} interface I extends J { public protected(set) int $p { get; } }", "Get-only"),
        ("interface I { public private(set) int $p { set; } }", "Set-only"),
        ("interface I { public protected(set) int $p { set; } }", "Set-only"),
    ] {
        assert_eq!(
            semantics_messages(&format!("<?php {source}")),
            [format!("{kind} virtual property `I::$p` must not specify asymmetric visibility.")],
            "{source}"
        );
    }
}
