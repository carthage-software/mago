use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn count_semantics(source: &str) -> usize {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(PHPVersion::PHP85).check(&file, program, &names);

    issues.iter().filter(|issue| issue.code.as_deref() == Some("semantics")).count()
}

#[test]
fn hook_with_multiple_final_modifiers_is_rejected() {
    for source in [
        "class A { public $a { final final get { return 1; } } }",
        "class A { public $a { final final set { } } }",
        "class A { public $a { FINAL final get => 1; } }",
        "trait T { public $a { final final get { return 1; } } }",
    ] {
        assert_eq!(count_semantics(&format!("<?php {source}")), 1, "{source}");
    }
}

#[test]
fn hook_with_three_final_modifiers_reports_each_duplicate() {
    assert_eq!(count_semantics("<?php class A { public $a { final final final get { return 1; } } }"), 2);
}

#[test]
fn hook_with_one_final_modifier_is_allowed() {
    for source in [
        "class A { public $a { final get { return 1; } } }",
        "class A { public $a { final get { return 1; } final set { } } }",
    ] {
        assert_eq!(count_semantics(&format!("<?php {source}")), 0, "{source}");
    }
}

#[test]
fn hook_with_one_final_and_another_modifier_reports_only_the_other_modifier() {
    assert_eq!(count_semantics("<?php class A { public $a { public final get { return 1; } } }"), 1);
    assert_eq!(count_semantics("<?php class A { public $a { final public get { return 1; } } }"), 1);
}
