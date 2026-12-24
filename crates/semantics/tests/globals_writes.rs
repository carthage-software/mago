use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn count_semantics(source: &str, version: PHPVersion) -> usize {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(version).check(&file, program, &names);

    issues.iter().filter(|issue| issue.code.as_deref() == Some("semantics")).count()
}

#[test]
fn whole_globals_writes_are_rejected_since_php_8_1() {
    for source in [
        "<?php function f() { $GLOBALS = []; }",
        "<?php function f() { $GLOBALS += []; }",
        "<?php function f() { $GLOBALS ??= []; }",
        "<?php function f() { $GLOBALS++; }",
        "<?php function f() { --$GLOBALS; }",
        "<?php function f() { unset($GLOBALS); }",
        "<?php function f() { [$GLOBALS] = [[]]; }",
        "<?php function f() { foreach ([[]] as $GLOBALS) {} }",
        "<?php function f() { foreach ([1] as $k => $GLOBALS) {} }",
        "<?php function f() { $i = 1; $GLOBALS = &$i; }",
        "<?php function f() { $x = [&$GLOBALS]; }",
        "<?php function f() { $r = &$GLOBALS; }",
        "<?php function f() { $GLOBALS[] = 1; }",
        "<?php function f() { $GLOBALS[][] = 1; }",
    ] {
        assert_eq!(count_semantics(source, PHPVersion::PHP81), 1, "{source}");
        assert_eq!(count_semantics(source, PHPVersion::PHP80), 0, "{source}");
    }
}

#[test]
fn globals_item_writes_are_accepted() {
    for source in [
        "<?php function f() { $GLOBALS['a'] = 1; }",
        "<?php function f() { $GLOBALS['a'][] = 1; }",
        "<?php function f() { unset($GLOBALS['a']); }",
        "<?php function f() { $GLOBALS['a']++; }",
        "<?php function f() { $copy = $GLOBALS; }",
        "<?php function f() { foreach ($GLOBALS as $name => $value) {} }",
    ] {
        assert_eq!(count_semantics(source, PHPVersion::PHP81), 0, "{source}");
    }
}
