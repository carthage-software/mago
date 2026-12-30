#![allow(clippy::unwrap_used)]

use std::borrow::Cow;
use std::collections::BTreeMap;

use mago_allocator::LocalArena;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::scanner::scan_program;
use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_syntax::parser::parse_file;

fn scan(source: &str) -> CodebaseMetadata {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"malformed.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(!program.has_errors(), "{:?}", program.errors);
    let names = NameResolver::new(&arena).resolve(program);

    scan_program(&arena, &file, program, &names, PHPVersion::LATEST)
}

fn issue_codes(mut metadata: CodebaseMetadata) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for issue in metadata.take_issues(true) {
        let Some(code) = issue.code else {
            panic!("scanning issue should have a code");
        };

        *counts.entry(code).or_insert(0) += 1;
    }

    counts
}

#[test]
fn unresolvable_variable_in_param_tag_is_reported() {
    let metadata = scan("<?php\n/** @param $unknown $x */\nfunction f(mixed $x): void {}\n");

    assert_eq!(issue_codes(metadata).get("invalid-param-tag"), Some(&1));
}

#[test]
fn parameter_link_in_param_tag_is_kept() {
    let metadata =
        scan("<?php\n/** @param $prototype $value */\nfunction f(mixed $prototype, mixed $value): void {}\n");

    assert!(issue_codes(metadata).is_empty());
}

#[test]
fn unresolvable_variable_as_return_tag_type_is_reported() {
    let metadata = scan("<?php\n/** @return $mixed */\nfunction g(): mixed { return 1; }\n");

    assert_eq!(issue_codes(metadata).get("invalid-return-tag"), Some(&1));
}

#[test]
fn parameter_link_as_return_tag_type_is_kept() {
    let metadata = scan("<?php\n/** @return $value */\nfunction g(mixed $value): mixed { return $value; }\n");

    assert!(issue_codes(metadata).is_empty());
}

#[test]
fn variable_as_property_var_tag_type_is_reported() {
    let metadata = scan("<?php\nclass C {\n/** @var $v */\npublic $v;\n}\n");

    assert_eq!(issue_codes(metadata).get("invalid-var-tag"), Some(&1));
}

#[test]
fn abutting_bracket_after_return_type_is_reported() {
    let metadata = scan("<?php\n/** @return array{a: string}> */\nfunction h(): array { return ['a' => 'b']; }\n");
    let codes = issue_codes(metadata);

    assert_eq!(codes.get("malformed-docblock-comment"), Some(&1));
    assert!(!codes.contains_key("invalid-return-tag"));
}

#[test]
fn well_formed_tags_are_silent() {
    let metadata = scan(
        "<?php\n/** @param int|string $x */\nfunction f(int|string $x): void {}\nclass C {\n/** @return $this */\npublic function fluent(): self { return $this; }\n}\n",
    );

    assert!(issue_codes(metadata).is_empty());
}

#[test]
fn well_formed_iterable_forms_are_silent() {
    let metadata = scan(
        "<?php\n/** @return iterable */\nfunction a(): iterable { return []; }\n/** @return iterable<string> */\nfunction b(): iterable { return []; }\n/** @param iterable<int, string> $x */\nfunction c(iterable $x): void {}\n/** @param iterable<mixed, string> $y */\nfunction d(iterable $y): void {}\n/** @return iterable<int, string> */\nfunction e(): iterable { return []; }\n",
    );

    assert!(issue_codes(metadata).is_empty());
}

#[test]
fn iterable_with_too_many_type_arguments_is_reported_once() {
    let metadata =
        scan("<?php\n/** @return iterable<string, string, string> */\nfunction g(): iterable { return []; }\n");
    let codes = issue_codes(metadata);

    assert_eq!(codes.get("invalid-return-tag"), Some(&1));
    assert_eq!(codes.len(), 1);
}

#[test]
fn iterable_with_too_many_type_arguments_in_param_is_reported_once() {
    let metadata =
        scan("<?php\n/** @param iterable<string, string, string> $rows */\nfunction g(iterable $rows): void {}\n");
    let codes = issue_codes(metadata);

    assert_eq!(codes.get("invalid-param-tag"), Some(&1));
    assert_eq!(codes.len(), 1);
}

#[test]
fn variable_as_parameter_var_tag_type_is_reported() {
    let metadata = scan("<?php\nfunction f(/** @var $value */ int $value): void {}\n");

    assert_eq!(issue_codes(metadata).get("invalid-var-tag"), Some(&1));
}

#[test]
fn malformed_parameter_docblock_is_reported() {
    let metadata = scan("<?php\n$f = static fn(/** @var array{ */ array $row): int => count($row);\n");

    assert_eq!(issue_codes(metadata).get("malformed-docblock-comment"), Some(&1));
}

#[test]
fn malformed_promoted_parameter_docblock_is_reported_once() {
    let metadata = scan("<?php\nclass C {\npublic function __construct(/** @var array{ */ public array $row) {}\n}\n");

    assert_eq!(issue_codes(metadata).get("malformed-docblock-comment"), Some(&1));
}

#[test]
fn function_like_issues_are_taken_in_source_order() {
    let mut metadata = scan(
        "<?php
/** @param int $x */
function h(): void {}
/** @param int $x */
function c(): void {}
class K {
    /** @param int $x */
    public function a(): void {}
    /** @param int $x */
    public function f(): void {}
}
/** @param int $x */
function b(): void {}
/** @param int $x */
function g(): void {}
/** @param int $x */
function e(): void {}
/** @param int $x */
function d(): void {}
",
    );

    let issues = metadata.take_issues(true);
    let offsets = issues.iter().filter_map(|issue| issue.primary_span()).map(|span| span.start.offset);

    assert_eq!(issues.len(), 8);
    assert!(offsets.is_sorted());
}
