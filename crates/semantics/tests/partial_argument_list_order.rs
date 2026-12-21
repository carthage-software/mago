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

#[test]
fn attribute_positional_argument_after_named_argument_is_rejected() {
    for source in ["<?php #[A(b: 1, 2)] class C {}", "<?php #[A, B(b: 1, 2)] function f() {}"] {
        assert_eq!(
            semantics_messages(source, PHPVersion::PHP85),
            ["Cannot use positional argument after a named argument."],
            "{source}"
        );
    }
}

#[test]
fn attribute_arguments_in_order_are_accepted() {
    for source in [
        "<?php #[A(1, b: 2)] class C {}",
        "<?php #[A(a: 1, b: 2)] class C {}",
        "<?php #[A(b: 1), B(2)] class C {}",
        "<?php #[A(b: 1)] #[B(2)] class C {}",
    ] {
        assert!(semantics_messages(source, PHPVersion::PHP85).is_empty(), "{source}");
    }
}

#[test]
fn attribute_unpacking_after_named_argument_is_reported_once() {
    assert_eq!(
        semantics_messages("<?php #[A(b: 1, ...[2])] class C {}", PHPVersion::PHP85),
        ["Cannot use argument unpacking in attribute arguments."]
    );
}

#[test]
fn anonymous_class_arguments_are_checked_like_call_arguments() {
    for (source, message) in [
        ("<?php new class(b: 1, 2) {};", "Cannot use positional argument after a named argument."),
        ("<?php new class(b: 1, ...[2]) {};", "Cannot use argument unpacking after a named argument."),
        ("<?php new class(...[1], 2) {};", "Cannot use positional argument after argument unpacking."),
    ] {
        assert_eq!(semantics_messages(source, PHPVersion::PHP85), [message], "{source}");
    }

    assert!(semantics_messages("<?php new class(1, ...[2], b: 3) {};", PHPVersion::PHP85).is_empty());
}

#[test]
fn anonymous_class_arguments_follow_the_php_version() {
    assert_eq!(
        semantics_messages("<?php new class(a: 1) {};", PHPVersion::PHP74),
        ["Named arguments are only available in PHP 8.0 and above."]
    );
    assert_eq!(
        semantics_messages("<?php new class(1,) {};", PHPVersion::PHP72),
        ["Trailing comma in function calls is only available in PHP 7.3 and later."]
    );
}
