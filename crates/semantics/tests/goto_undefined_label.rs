use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn semantics_notes(source: &str) -> Vec<Vec<String>> {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(PHPVersion::PHP85).check(&file, program, &names);

    issues
        .iter()
        .filter(|issue| issue.code.as_deref() == Some("semantics"))
        .map(|issue| issue.notes.iter().map(ToString::to_string).collect())
        .collect()
}

#[test]
fn goto_to_a_defined_label_is_accepted() {
    assert!(semantics_notes("<?php goto a; goto b; a: echo 1; b: echo 2;").is_empty());
}

#[test]
fn each_goto_to_an_undefined_label_is_reported() {
    assert_eq!(semantics_notes("<?php goto a; goto c; goto d; a: echo 1;").len(), 2);
}

#[test]
fn goto_to_an_undefined_label_suggests_a_label_with_another_case() {
    assert_eq!(
        semantics_notes("<?php goto a; goto B; a: echo 1; b: echo 2;"),
        vec![vec!["The `goto` label `B` was not found. Did you mean `b`?".to_string()]]
    );
}
