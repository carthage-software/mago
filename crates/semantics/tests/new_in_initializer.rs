use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn has_semantics_issue(source: &str, version: PHPVersion) -> bool {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(version).check(&file, program, &names);

    issues.iter().any(|issue| issue.code.as_deref() == Some("semantics"))
}

const INITIALIZERS: [&str; 5] = [
    "<?php const CLOCK = new DateTimeZone('UTC');",
    "<?php #[Zone(new DateTimeZone('UTC'))] final class K {}",
    "<?php function f(?DateTimeZone $zone = new DateTimeZone('UTC')) {}",
    "<?php $f = fn($zone = [new DateTimeZone('UTC')]) => $zone;",
    "<?php function f() { static $zone = new DateTimeZone('UTC'); }",
];

#[test]
fn new_in_an_initializer_is_allowed_since_php_8_1() {
    for source in INITIALIZERS {
        assert!(!has_semantics_issue(source, PHPVersion::new(8, 1, 0)), "{source}");
    }
}

#[test]
fn new_in_an_initializer_is_rejected_before_php_8_1() {
    for source in INITIALIZERS {
        assert!(has_semantics_issue(source, PHPVersion::new(8, 0, 0)), "{source}");
    }
}

#[test]
fn a_parameter_default_is_a_constant_expression() {
    let allowed = "<?php function f($a = -1, $b = [PHP_EOL . 'x', 'k' => K::A['n']], $c = __DIR__ . '/a', $d = (1 + 2) ?: null) {}";

    assert!(!has_semantics_issue(allowed, PHPVersion::new(8, 5, 0)));
    assert!(has_semantics_issue("<?php function f($a = time()) {}", PHPVersion::new(8, 5, 0)));
    assert!(has_semantics_issue("<?php function f($a, $b = $a) {}", PHPVersion::new(8, 5, 0)));
}

#[test]
fn a_static_variable_starts_as_any_expression_since_php_8_3() {
    let source = "<?php function f() { static $now = time(); }";

    assert!(!has_semantics_issue(source, PHPVersion::new(8, 3, 0)));
    assert!(has_semantics_issue(source, PHPVersion::new(8, 2, 0)));
}
