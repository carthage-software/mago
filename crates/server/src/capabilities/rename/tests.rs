#![allow(clippy::unwrap_used)]

use mago_database::DatabaseReader;
use mago_database::file::FileType;
use mago_word::word;

use super::*;
use crate::testing::{NO_FEATURES, scanned};

fn server(files: &[(&str, &str)]) -> Server {
    typed_server(&files.iter().map(|(name, source)| (*name, *source, FileType::Host)).collect::<Vec<_>>())
}

fn typed_server(files: &[(&str, &str, FileType)]) -> Server {
    scanned(files, NO_FEATURES)
}

fn apply(source: &str, edits: &[TextReplacement]) -> String {
    let mut edits: Vec<_> = edits.iter().collect();
    edits.sort_unstable_by_key(|edit| std::cmp::Reverse(edit.range.start));
    let mut result = source.to_owned();
    for edit in edits {
        result.replace_range(edit.range.start as usize..edit.range.end as usize, &edit.new_text);
    }
    result
}

#[test]
fn rename_returns_byte_edits_for_files_without_paths() {
    let declaration = "<?php namespace Lib; class Target {}";
    let docs = "<?php namespace App; use Lib\\Target; /** @var Target */ $value = new Target();";
    let local = "<?php /* 😀 */ use Lib\\Target; $item = new Target(); echo $item;";
    let files = [("lib.php", declaration), ("docs.php", docs), ("local.php", local)];
    let mut server = server(&files);
    let id = |server: &Server, name: &str| server.database().get_id(name.as_bytes()).unwrap();
    for (name, source, needle) in [("lib.php", declaration, "Target"), ("local.php", local, "Target();")] {
        let file = id(&server, name);
        let offset = source.find(needle).unwrap() as u32;
        assert_eq!(server.get_prepare_rename(file, offset), Ok(Range::new(offset, offset + 6)), "{name}");
        let edits = server.get_rename(file, offset, "Renamed").unwrap();
        assert_eq!(edits.len(), files.len(), "{name}");
        for (name, source) in files {
            assert_eq!(apply(source, &edits[&id(&server, name)]), source.replace("Target", "Renamed"));
        }
    }

    let file = id(&server, "local.php");
    let offset = local.find("$item").unwrap() as u32;
    let edits = server.get_rename(file, offset, "value").unwrap();
    assert_eq!(edits.len(), 1);
    assert_eq!(apply(local, &edits[&file]), local.replace("$item", "$value"));
}

#[test]
fn names_imported_without_an_alias_rename_their_declaration() {
    let library = "<?php namespace Lib; class Target {} function work(): void {} const FLAG = 1;";
    let caller = "<?php namespace App; use Lib\\Target; use function Lib\\work; use const Lib\\FLAG;
        /** @param Target $target */ function run(Target $target): void { new Target(); work(); echo FLAG; }";
    let mut server = server(&[("lib.php", library), ("app.php", caller)]);
    let id = |server: &Server, name: &str| server.database().get_id(name.as_bytes()).unwrap();
    let (declared, used) = (id(&server, "lib.php"), id(&server, "app.php"));
    for (needle, old, new) in
        [("Target();", "Target", "Renamed"), ("work();", "work", "execute"), ("FLAG; }", "FLAG", "LIMIT")]
    {
        let edits = server.get_rename(used, caller.find(needle).unwrap() as u32, new).unwrap();
        assert_eq!(apply(library, &edits[&declared]), library.replace(old, new));
        assert_eq!(apply(caller, &edits[&used]), caller.replace(old, new));
    }
}

#[test]
fn imported_names_declared_outside_the_project_are_refused() {
    let vendor = "<?php namespace Lib; class Target {} class Nested {}";
    let caller = "<?php use Lib\\Target; use Lib\\Nested as Own; new Target(); new Target\\Child(); new Own();";
    let mut server =
        typed_server(&[("vendor/lib.php", vendor, FileType::Vendored), ("app.php", caller, FileType::Host)]);
    let file = server.database().get_id(b"app.php").unwrap();
    for (needle, reason) in [("Target()", RefusalReason::External), ("Target\\", RefusalReason::NamespaceSegment)] {
        let offset = caller.find(needle).unwrap() as u32;
        assert_eq!(server.get_prepare_rename(file, offset).unwrap_err().reason, reason, "{needle}");
        assert_eq!(server.get_rename(file, offset, "Renamed").unwrap_err().reason, reason, "{needle}");
    }
    let edits = server.get_rename(file, caller.find("Own()").unwrap() as u32, "Mine").unwrap();
    assert_eq!(apply(caller, &edits[&file]), caller.replace("Own", "Mine"));
}

#[test]
fn refusals_carry_reason_and_location() {
    let callback = "<?php function run(): void {} $fn = 'run';";
    let local = "<?php function f(array $commands) { foreach ($commands as $command) {} }";
    let first = "<?php class DeleteController {}";
    let second = "<?php class IndexController {}";
    let files = [("callback.php", callback), ("local.php", local), ("a.php", first), ("b.php", second)];
    let mut server = server(&files);
    let id = |server: &Server, name: &str| server.database().get_id(name.as_bytes()).unwrap();
    let at = |reason, file, source: &str, needle: &str| {
        let start = source.find(needle).unwrap() as u32;
        RenameRefusal::at(reason, file, Range::new(start, start + needle.len() as u32))
    };

    let file = id(&server, "callback.php");
    let offset = callback.find("run").unwrap() as u32;
    let expected = at(RefusalReason::StringReference { proposed: false }, file, callback, "'run'");
    assert_eq!(server.get_prepare_rename(file, offset), Err(expected));
    assert_eq!(server.get_rename(file, offset, "execute").unwrap_err(), expected);

    let file = id(&server, "local.php");
    let offset = local.find("$command)").unwrap() as u32;
    assert_eq!(server.get_prepare_rename(file, offset), Ok(Range::new(offset + 1, offset + 8)));
    assert_eq!(
        server.get_rename(file, offset, "commands").unwrap_err(),
        at(RefusalReason::BindingTaken, file, local, "$commands")
    );

    let file = id(&server, "a.php");
    let offset = first.find("DeleteController").unwrap() as u32;
    assert_eq!(
        server.get_rename(file, offset, "IndexController").unwrap_err(),
        at(RefusalReason::NameTaken, id(&server, "b.php"), second, "IndexController")
    );
    assert_eq!(
        server.get_rename(file, offset, "123bad").unwrap_err(),
        RenameRefusal::new(RefusalReason::InvalidName(crate::NameProblem::NotIdentifier))
    );

    let unknown = FileId::new(b"unknown.php");
    assert_eq!(server.get_prepare_rename(unknown, 0), Err(RenameRefusal::new(RefusalReason::NoSymbol)));
    assert_eq!(server.get_prepare_rename(file, 0).unwrap_err().reason, RefusalReason::NoSymbol);
}

fn at(reason: RefusalReason, file: FileId, source: &str, needle: &str, name: &str) -> RenameRefusal {
    let start = (source.find(needle).unwrap() + needle.find(name).unwrap()) as u32;
    RenameRefusal::at(reason, file, Range::new(start, start + name.len() as u32))
}

#[test]
fn php_provided_enum_methods_refuse_the_families_they_join() {
    let source =
        "<?php interface HasCases { public static function cases(): array; } enum Kind implements HasCases { case A; }";
    let mut server = server(&[("a.php", source)]);
    let file = server.database().get_id(b"a.php").unwrap();
    let offset = source.find("cases").unwrap() as u32;
    let expected = at(RefusalReason::EnumMethod, file, source, "enum Kind", "Kind");
    assert_eq!(server.get_prepare_rename(file, offset), Err(expected));
    assert_eq!(server.get_rename(file, offset, "all").unwrap_err(), expected);
}

#[test]
fn outside_family_refusals_name_the_overridden_declaration() {
    let base = "<?php abstract class Base { public function run(int $value): void {} }";
    let local = "<?php class Local extends Base { public function run(int $value): void {} }";
    let siblings: Vec<_> = (0..6)
        .map(|index| {
            (
                format!("vendor/a_sibling_{index}.php"),
                format!("<?php class Sibling{index} extends Base {{ public function run(int $value): void {{}} }}"),
            )
        })
        .collect();
    for _ in 0..3 {
        let mut files = vec![("vendor/z_base.php", base, FileType::Vendored), ("local.php", local, FileType::Host)];
        files.extend(siblings.iter().map(|(name, source)| (name.as_str(), source.as_str(), FileType::Vendored)));
        let mut server = typed_server(&files);
        let base_id = server.database().get_id(b"vendor/z_base.php").unwrap();
        let file = server.database().get_id(b"local.php").unwrap();
        for (needle, name) in [("run(", "run"), ("$value", "$value")] {
            let offset = local.find(needle).unwrap() as u32;
            let expected = at(RefusalReason::External, base_id, base, needle, name);
            for _ in 0..3 {
                assert_eq!(server.get_prepare_rename(file, offset), Err(expected), "{needle}");
                assert_eq!(server.get_rename(file, offset, "renamed").unwrap_err(), expected, "{needle}");
            }
        }
    }
}

#[test]
fn runtime_declarations_are_refused_before_renaming() {
    let source =
        "<?php define('LIMIT', 1); echo LIMIT; class Target {} class_alias(Target::class, 'Alias'); new Alias();";
    let mut server = server(&[("a.php", source)]);
    let file = server.database().get_id(b"a.php").unwrap();
    for (needle, call) in [("LIMIT;", "define('LIMIT', 1)"), ("Alias()", "class_alias(Target::class, 'Alias')")] {
        let offset = source.find(needle).unwrap() as u32;
        let expected = at(RefusalReason::RuntimeDeclaration, file, source, call, call);
        assert_eq!(server.get_prepare_rename(file, offset), Err(expected), "{needle}");
        assert_eq!(server.get_rename(file, offset, "Renamed").unwrap_err(), expected, "{needle}");
    }
}

#[test]
fn incomplete_hierarchies_keep_the_written_ancestor_name() {
    let source = "<?php class Child extends Missing\\Parent_ implements MissingB, MissingA { function run(): void {} }";
    let mut server = server(&[("a.php", source)]);
    let file = server.database().get_id(b"a.php").unwrap();
    let offset = source.find("run").unwrap() as u32;
    assert_eq!(
        server.get_prepare_rename(file, offset),
        Err(at(RefusalReason::IncompleteHierarchy(word("Missing\\Parent_")), file, source, "Child", "Child"))
    );
}

#[test]
fn a_key_template_is_not_a_reference_to_a_class_of_the_same_name() {
    let source = "<?php class T {} /** @var array<K of string, class-string-map<T of T, list<T>>> $a */ $a = [];\
        /** @var class-string-map<T, T> $b */ $b = []; /** @var array<T, T> $c */ $c = [];";
    let mut server = server(&[("a.php", source)]);
    let file = server.database().get_id(b"a.php").unwrap();
    let edits = server.get_rename(file, source.find("T {}").unwrap() as u32, "Renamed").unwrap();
    let edits: Vec<_> = edits.into_values().flatten().collect();

    assert_eq!(
        apply(source, &edits),
        source
            .replace("class T {}", "class Renamed {}")
            .replace("T of T,", "T of Renamed,")
            .replace("array<T, T>", "array<Renamed, Renamed>"),
    );
}
