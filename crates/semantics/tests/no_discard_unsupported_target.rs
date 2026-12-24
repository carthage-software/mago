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

const REJECTED: [&str; 15] = [
    "<?php class C { #[\\NoDiscard] public function __construct() {} }",
    "<?php class C { #[\\NoDiscard] public function __destruct() {} }",
    "<?php class C { #[\\NoDiscard] public function __clone() {} }",
    "<?php class C { #[\\NoDiscard] public function __set($n, $v) {} }",
    "<?php class C { #[\\NoDiscard] public function __unset($n) {} }",
    "<?php class C { #[\\NoDiscard] public function __unserialize(array $d) {} }",
    "<?php class C { #[\\NoDiscard] public function __wakeup() {} }",
    "<?php class C { #[\\NoDiscard] public function __CONSTRUCT() {} }",
    "<?php trait T { #[\\NoDiscard] public function __construct() {} }",
    "<?php interface I { #[\\NoDiscard] public function __construct(); }",
    "<?php use NoDiscard as ND; class C { #[ND] public function __construct() {} }",
    "<?php $o = new class { #[\\NoDiscard] public function __construct() {} };",
    "<?php class C { public string $p { #[\\NoDiscard] get { return 'a'; } } }",
    "<?php class C { public string $p { #[\\NoDiscard] set(string $value) { $this->p = $value; } } }",
    "<?php class C { public int $p { #[\\NoDiscard] get => 1; } }",
];

#[test]
fn no_discard_on_an_unsupported_method_or_hook_is_rejected() {
    for source in REJECTED {
        assert_eq!(count_semantics(source, PHPVersion::PHP85), 1, "{source}");
    }
}

#[test]
fn no_discard_on_an_unsupported_method_or_hook_is_accepted_before_php_8_5() {
    for source in REJECTED {
        assert_eq!(count_semantics(source, PHPVersion::PHP84), 0, "{source}");
    }
}

#[test]
fn no_discard_on_each_hook_is_rejected() {
    assert_eq!(
        count_semantics(
            "<?php class C { public int $p = 0 { #[\\NoDiscard] get => $this->p; #[\\NoDiscard] set => $value; } }",
            PHPVersion::PHP85
        ),
        2
    );
}

#[test]
fn no_discard_on_a_hook_with_delayed_target_validation_is_accepted() {
    for source in [
        "<?php class C { public int $p { #[\\DelayedTargetValidation] #[\\NoDiscard] get => 1; } }",
        "<?php class C { public int $p { #[\\NoDiscard, \\DelayedTargetValidation] get => 1; } }",
        "<?php use DelayedTargetValidation as D; class C { public int $p { #[D] #[\\NoDiscard] get => 1; } }",
    ] {
        assert_eq!(count_semantics(source, PHPVersion::PHP85), 0, "{source}");
    }
}

#[test]
fn delayed_target_validation_applies_only_to_its_own_hook_and_not_to_methods() {
    for source in [
        "<?php class C { public int $p = 0 { #[\\DelayedTargetValidation] get => $this->p; #[\\NoDiscard] set => $value; } }",
        "<?php class C { #[\\DelayedTargetValidation] public int $p { #[\\NoDiscard] get => 1; } }",
        "<?php class C { #[\\DelayedTargetValidation] #[\\NoDiscard] public function __construct() {} }",
        "<?php class C { #[\\DelayedTargetValidation, \\NoDiscard] public function __clone() {} }",
    ] {
        assert_eq!(count_semantics(source, PHPVersion::PHP85), 1, "{source}");
    }
}

#[test]
fn no_discard_on_a_void_magic_method_is_reported_once() {
    assert_eq!(
        count_semantics("<?php class C { #[\\NoDiscard] public function __clone(): void {} }", PHPVersion::PHP85),
        1
    );
}

#[test]
fn no_discard_on_other_methods_is_accepted() {
    for source in [
        "<?php class C { #[\\NoDiscard] public function __get($n) { return 1; } }",
        "<?php class C { #[\\NoDiscard] public function __call($n, $a) { return 1; } }",
        "<?php class C { #[\\NoDiscard] public function __toString(): string { return ''; } }",
        "<?php class C { #[\\NoDiscard] public function __isset($n) { return true; } }",
        "<?php class C { #[\\NoDiscard] public function __serialize(): array { return []; } }",
        "<?php class C { #[\\NoDiscard] public function f(): int { return 1; } }",
        "<?php namespace N; class C { #[NoDiscard] public function __construct() {} }",
        "<?php #[\\NoDiscard] function __construct(): int { return 1; }",
        "<?php class C { public int $p { #[Foo] get => 1; } }",
    ] {
        assert_eq!(count_semantics(source, PHPVersion::PHP85), 0, "{source}");
    }
}

#[test]
fn no_discard_on_a_never_returning_magic_method_is_reported_once() {
    assert_eq!(
        count_semantics(
            "<?php class C { #[\\NoDiscard] public function __set($n, $v): never { exit; } }",
            PHPVersion::PHP85
        ),
        1
    );
}
