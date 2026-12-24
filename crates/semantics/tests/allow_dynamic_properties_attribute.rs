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
fn allow_dynamic_properties_on_a_class_like_without_dynamic_properties_is_rejected() {
    for source in [
        "<?php #[\\AllowDynamicProperties] interface I {}",
        "<?php #[\\AllowDynamicProperties] trait T {}",
        "<?php #[\\AllowDynamicProperties] enum E {}",
        "<?php #[\\AllowDynamicProperties] readonly class A {}",
        "<?php $a = new #[\\AllowDynamicProperties] readonly class {};",
        "<?php #[Foo, \\allowdynamicproperties] interface I {}",
        "<?php namespace N; use AllowDynamicProperties as Dynamic; #[Dynamic] interface I {}",
    ] {
        assert_eq!(count_semantics(source, PHPVersion::PHP85), 1, "{source}");
        assert_eq!(count_semantics(source, PHPVersion::PHP86), 1, "{source}");
    }
}

#[test]
fn allow_dynamic_properties_on_a_class_is_accepted() {
    for source in [
        "<?php #[\\AllowDynamicProperties] class A {}",
        "<?php #[\\AllowDynamicProperties] abstract class A {}",
        "<?php #[\\AllowDynamicProperties] final class A { public readonly int $a; }",
        "<?php $a = new #[\\AllowDynamicProperties] class {};",
        "<?php namespace N; #[AllowDynamicProperties] interface I {}",
    ] {
        assert_eq!(count_semantics(source, PHPVersion::PHP85), 0, "{source}");
        assert_eq!(count_semantics(source, PHPVersion::PHP86), 0, "{source}");
    }
}

#[test]
fn allow_dynamic_properties_with_delayed_target_validation_is_accepted_from_php_85() {
    for source in [
        "<?php #[\\AllowDynamicProperties] #[\\DelayedTargetValidation] enum E {}",
        "<?php #[\\delayedtargetvalidation, \\AllowDynamicProperties] trait T {}",
        "<?php use DelayedTargetValidation as Delayed; #[Delayed] #[\\AllowDynamicProperties] interface I {}",
    ] {
        assert_eq!(count_semantics(source, PHPVersion::PHP85), 0, "{source}");
        assert_eq!(count_semantics(source, PHPVersion::PHP86), 0, "{source}");
    }

    assert_eq!(
        count_semantics("<?php #[\\AllowDynamicProperties] #[\\DelayedTargetValidation] enum E {}", PHPVersion::PHP84),
        1
    );
    assert_eq!(
        count_semantics(
            "<?php namespace N; #[DelayedTargetValidation] #[\\AllowDynamicProperties] interface I {}",
            PHPVersion::PHP85
        ),
        1
    );
}

#[test]
fn allow_dynamic_properties_is_checked_from_php_82_on_enums_from_php_84_and_on_readonly_anonymous_classes_from_php_83()
{
    assert_eq!(count_semantics("<?php #[\\AllowDynamicProperties] interface I {}", PHPVersion::PHP81), 0);
    assert_eq!(count_semantics("<?php #[\\AllowDynamicProperties] interface I {}", PHPVersion::PHP82), 1);
    assert_eq!(count_semantics("<?php #[\\AllowDynamicProperties] enum E {}", PHPVersion::PHP83), 0);
    assert_eq!(count_semantics("<?php #[\\AllowDynamicProperties] enum E {}", PHPVersion::PHP84), 1);
    assert_eq!(count_semantics("<?php $a = new #[\\AllowDynamicProperties] readonly class {};", PHPVersion::PHP82), 1);
}
