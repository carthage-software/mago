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

const SOURCES: [&str; 4] =
    ["<?php echo $s{0};", "<?php $s{0} = 'x';", "<?php echo $a->b{0};", "<?php echo \"{$s{0}}\";"];

#[test]
fn brace_offset_access_is_rejected_from_php_8_0() {
    for source in SOURCES {
        assert_eq!(count_semantics(source, PHPVersion::PHP80), 1, "{source}");
        assert_eq!(count_semantics(source, PHPVersion::PHP85), 1, "{source}");
    }
}

#[test]
fn brace_offset_access_is_accepted_before_php_8_0() {
    for source in SOURCES {
        assert_eq!(count_semantics(source, PHPVersion::PHP74), 0, "{source}");
        assert_eq!(count_semantics(source, PHPVersion::PHP70), 0, "{source}");
    }
}

#[test]
fn bracket_offset_access_is_accepted() {
    assert_eq!(count_semantics("<?php echo $s[0]; $s[1] = 'x';", PHPVersion::PHP85), 0);
}
