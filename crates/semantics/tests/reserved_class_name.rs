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

fn count_semantics(source: &str) -> usize {
    semantics_messages(source, PHPVersion::PHP85).len()
}

fn reserved_messages(source: &str, version: PHPVersion) -> Vec<String> {
    semantics_messages(source, version)
        .into_iter()
        .filter(|message| message.contains("name cannot be a reserved keyword"))
        .collect()
}

#[test]
fn reserved_type_name_is_rejected_as_a_class_name() {
    for name in ["bool", "float", "int", "string", "void", "iterable", "object", "mixed"] {
        assert_eq!(count_semantics(&format!("<?php class {name} {{}}")), 1, "class {name}");
    }

    assert_eq!(count_semantics("<?php namespace App\\Support; final class Object {}"), 1);
}

#[test]
fn soft_reserved_name_is_accepted_as_a_class_name() {
    assert_eq!(count_semantics("<?php class Resource {}"), 0);
    assert_eq!(count_semantics("<?php class Numeric {}"), 0);
}

const NEVER_DECLARATIONS: [(&str, &str); 7] = [
    ("<?php class never {}", "Class `never` name cannot be a reserved keyword."),
    ("<?php class Never {}", "Class `Never` name cannot be a reserved keyword."),
    ("<?php class NEVER {}", "Class `NEVER` name cannot be a reserved keyword."),
    ("<?php namespace Foo; class never {}", "Class `never` name cannot be a reserved keyword."),
    ("<?php interface never {}", "Interface `never` name cannot be a reserved keyword."),
    ("<?php trait never {}", "Trait `never` name cannot be a reserved keyword."),
    ("<?php enum never {}", "Enum `never` name cannot be a reserved keyword."),
];

#[test]
fn never_is_a_reserved_class_like_name_from_php_8_1() {
    for version in [PHPVersion::PHP81, PHPVersion::PHP85] {
        for (source, message) in NEVER_DECLARATIONS {
            assert_eq!(reserved_messages(source, version), vec![message.to_string()], "{source} on {version}");
        }
    }
}

#[test]
fn never_is_an_allowed_class_like_name_in_php_8_0() {
    for source in [
        "<?php class never {}",
        "<?php class Never {}",
        "<?php interface never {}",
        "<?php trait never {}",
        "<?php enum never {}",
    ] {
        assert!(reserved_messages(source, PHPVersion::PHP80).is_empty(), "{source}");
    }
}

#[test]
fn other_uses_of_never_are_not_reported() {
    for source in [
        "<?php class Neverland {}",
        "<?php interface NeverMind {}",
        "<?php function never(): void {}",
        "<?php const never = 1;",
        "<?php class A extends never {}",
        "<?php class A implements never {}",
        "<?php interface I extends never {}",
    ] {
        assert!(reserved_messages(source, PHPVersion::PHP85).is_empty(), "{source}");
    }
}
