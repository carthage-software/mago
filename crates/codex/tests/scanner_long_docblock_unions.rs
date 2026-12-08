#![allow(clippy::unwrap_used)]

use std::borrow::Cow;
use std::thread;

use mago_allocator::LocalArena;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::scanner::scan_program;
use mago_codex::ttype::union::TUnion;
use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_syntax::parser::parse_file;

/// Just below the docblock parser's nesting limit.
const MEMBERS: usize = 511;

fn scan(source: &str) -> CodebaseMetadata {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"long-unions.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(!program.has_errors(), "{:?}", program.errors);
    let names = NameResolver::new(&arena).resolve(program);

    scan_program(&arena, &file, program, &names, PHPVersion::LATEST)
}

/// Scans `@return <union>` on a thread with the smallest stack Mago allows its workers (`MINIMUM_STACK_SIZE`).
fn return_type_of(union: String) -> TUnion {
    thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let codebase = scan(&format!("<?php\n/** @return {union} */\nfunction f() {{ return 1; }}\n"));

            codebase.get_function(b"f").unwrap().return_type_metadata.as_ref().unwrap().type_union.clone()
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn long_union_is_built_without_overflowing_the_stack() {
    let union = (1..=MEMBERS).map(|value| value.to_string()).collect::<Vec<_>>().join("|");

    let ty = return_type_of(union);

    assert_eq!(ty.types.len(), MEMBERS);
    assert!(!ty.is_nullable());
}

#[test]
fn long_union_with_null_members_is_built_without_overflowing_the_stack() {
    let union = (1..=MEMBERS / 2).map(|value| format!("{value}|null")).collect::<Vec<_>>().join("|");

    let ty = return_type_of(union);

    assert_eq!(ty.types.len(), MEMBERS / 2 + 1);
    assert!(ty.is_nullable());
}
