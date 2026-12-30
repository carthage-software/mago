use serde_json::Value;
use serde_json::json;
use tempfile::TempDir;

use crate::language_server::ServerConfig;

use super::harness::Harness;
use super::harness::position;
use super::harness::write_files;
use super::references::apply;
use super::references::prepare_at;
use super::references::rename_at;
use super::references::rename_messages;

async fn prepare(h: &mut Harness, source: &str, needle: &str) -> Result<Value, String> {
    let at = position(source, source.find(needle).unwrap());
    prepare_at(h, "a.php", at.line, at.character).await
}

async fn assert_refused(h: &mut Harness, source: &str, needle: &str, name: &str, reason: &str) {
    assert_eq!(prepare(h, source, needle).await, Err(format!("Cannot rename: {reason}")), "{needle}");
    assert_rename_refused(h, source, needle, name, reason).await;
}

async fn assert_rename_refused(h: &mut Harness, source: &str, needle: &str, name: &str, reason: &str) {
    let expected = Err(format!("Cannot rename to \"{name}\": {reason}"));
    assert_eq!(rename_at(h, "a.php", source, needle, name).await, expected, "{needle}");
}

/// Check that both refusals say that `path` declares `snippet` outside the project sources.
async fn assert_vendored(h: &mut Harness, source: &str, needle: &str, name: &str, snippet: &str, path: &str) {
    let reason = format!("{snippet} is declared outside the project sources, at ");
    let prepared = prepare(h, source, needle).await.unwrap_err();
    let renamed = rename_at(h, "a.php", source, needle, name).await.unwrap_err();
    for (refusal, start) in [(prepared, "Cannot rename"), (renamed, &*format!("Cannot rename to \"{name}\""))] {
        assert!(refusal.starts_with(&format!("{start}: {reason}")), "{needle}: {refusal}");
        assert!(refusal.ends_with(&format!("{path}.")), "{needle}: {refusal}");
    }
}

async fn start_vendored(source: &str, files: &[(&str, &str)]) -> (Harness, TempDir) {
    let vendor = tempfile::tempdir().unwrap();
    write_files(vendor.path(), files);
    let mut config = ServerConfig::default();
    config.configuration.source.includes = vec![vendor.path().to_str().unwrap().to_owned()];
    (Harness::start_with(&[("a.php", source)], config, json!({})).await, vendor)
}

#[tokio::test]
async fn function_name_in_string_is_reported() {
    let source = r"<?php namespace Lib; if (!function_exists('Lib\run')) { function run(): void {} }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let reason = r"the name appears in the string 'Lib\run' at a.php:1, which PHP may resolve at runtime.";
    assert_refused(&mut h, source, "run()", "execute", reason).await;
}

#[tokio::test]
async fn invalid_names_explain_the_problem() {
    let source =
        "<?php class Box { const LIMIT = 1; public function size(): int { $count = self::LIMIT; return $count; } }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, name, reason) in [
        ("$count =", "123bad", "it is not a valid PHP identifier."),
        ("$count =", "not valid", "it is not a valid PHP identifier."),
        ("$count =", "", "the new name is empty."),
        ("$count =", "this", "it is a reserved variable name."),
        ("Box", "self", "it is a reserved type name."),
        ("Box", "function", "it is a reserved PHP keyword."),
        ("LIMIT =", "class", "class is reserved for the ::class constant."),
        ("size", "__size", "method names starting with __ are reserved for magic methods."),
    ] {
        assert_rename_refused(&mut h, source, needle, name, reason).await;
    }
}

#[tokio::test]
async fn collisions_name_the_other_declaration() {
    for (source, needle, name, reason) in [
        (
            "<?php function f(array $commands) { foreach ($commands as $command) {} }",
            "$command)",
            "commands",
            "$commands is already defined in the same scope at a.php:1.",
        ),
        ("<?php class DeleteController {}", "Delete", "IndexController", "IndexController already exists at b.php:2."),
        (
            "<?php class Left { function go(): void {} } class Right { function go(): void {} } function f(Left|Right $x): void { $x->go(); }",
            "go()",
            "run",
            "go at a.php:1 may also refer to a member outside this rename.",
        ),
    ] {
        let mut h = Harness::start(&[("a.php", source), ("b.php", "<?php\nclass IndexController {}")]).await;
        assert_rename_refused(&mut h, source, needle, name, reason).await;
    }
}

#[tokio::test]
async fn namespace_imports_are_refused_with_their_name() {
    let library = r"<?php namespace Psl\Str; function pad(): string { return ''; }";
    let source = r"<?php namespace App; use Psl\Str; Str\pad();";
    let mut h = Harness::start(&[("lib.php", library), ("a.php", source)]).await;
    let reason = r"Psl\Str is a namespace import at a.php:1; namespace renames are not supported.";
    assert_refused(&mut h, source, "Str;", "S", reason).await;
}

#[tokio::test]
async fn vendor_declarations_are_named() {
    let library = "<?php class VendorThing {} const VENDOR_TOKEN = 1;\nclass Bag { public function getString(): string { return ''; } }";
    let source =
        "<?php new VendorThing(); echo VENDOR_TOKEN; function f(Bag $bag): string { return $bag->getString(); }";
    let (mut h, _vendor) = start_vendored(source, &[("library.php", library)]).await;
    for (name, line) in [("VendorThing", 1), ("VENDOR_TOKEN", 1), ("getString", 2)] {
        assert_vendored(&mut h, source, name, "Renamed", name, &format!("library.php:{line}")).await;
    }
}

#[tokio::test]
async fn builtin_magic_and_dynamic_methods_are_named() {
    let source = "<?php strlen('x'); class Text { public function __toString(): string { return ''; } }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, reason) in
        [("strlen", "strlen is declared in PHP's builtin stubs."), ("__toString", "__toString is a magic method.")]
    {
        assert_eq!(prepare(&mut h, source, needle).await, Err(format!("Cannot rename: {reason}")));
    }

    let source = "<?php class Runner { function run(): void {} } function call(Runner $runner, string $method): void { $runner->$method(); }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    let refusal = rename_at(&mut h, "a.php", source, "run()", "execute").await.unwrap_err();
    assert!(refusal.contains("$method at a.php:1"), "{refusal}");
}

#[tokio::test]
async fn nothing_at_cursor_is_null_for_prepare_and_error_for_rename() {
    let source = "<?php\n\n$value = 1;";
    let mut h = Harness::start(&[("a.php", source)]).await;
    assert!(prepare(&mut h, source, "\n$value").await.unwrap().is_null());
    assert_rename_refused(&mut h, source, "\n$value", "item", "no renameable symbol at the cursor.").await;
    assert!(rename_messages(&mut h).await.is_empty());
}

#[tokio::test]
async fn php_provided_enum_methods_and_their_parameters_are_builtin() {
    let source =
        "<?php enum Status: string { case Draft = 'draft'; } enum Size: int { case Small = 1; } enum Flag { case On; }
interface HasCases { public static function cases(): array; } enum Kind implements HasCases { case A; }
function f(): void { Status::cases(); Size::from(1); Status::tryFrom(value: 'draft'); }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, expected) in [
        ("cases();", "cases is declared in PHP's builtin stubs."),
        ("from(1)", "from is declared in PHP's builtin stubs."),
        ("value:", "value is declared in PHP's builtin stubs."),
        ("cases(): array", "PHP generates this method for the enum Kind at a.php:2."),
    ] {
        assert_refused(&mut h, source, needle, "renamed", expected).await;
    }
}

#[tokio::test]
async fn vendor_family_refusals_name_the_overridden_declaration() {
    let base = "<?php enum VendorStatus { case On; } abstract class VendorCommand { public function execute(int $input): int { return $input; } }";
    let siblings: Vec<_> = (0..12)
        .map(|index| {
            let body = "public function execute(int $input): int { return $input; }";
            let class = format!("<?php class VendorSibling{index} extends VendorCommand {{ {body} }}");
            (format!("a_sibling_{index}.php"), class)
        })
        .collect();
    let mut files: Vec<_> = siblings.iter().map(|(name, class)| (name.as_str(), class.as_str())).collect();
    files.push(("z_base.php", base));
    let source =
        "<?php class LocalCommand extends VendorCommand { public function execute(int $input): int { return $input; } }
function run(VendorCommand $command): void { $command->execute(input: 1); VendorStatus::cases(); }";
    for _ in 0..3 {
        let (mut h, _vendor) = start_vendored(source, &files).await;
        for (needle, snippet) in [("execute(int", "execute"), ("$input)", "$input"), ("input: 1", "$input")] {
            assert_vendored(&mut h, source, needle, "renamed", snippet, "z_base.php:1").await;
        }
        let reason = "cases is declared in PHP's builtin stubs.";
        assert_rename_refused(&mut h, source, "cases()", "all", reason).await;
    }
}

#[tokio::test]
async fn named_arguments_of_builtin_methods_are_builtin() {
    let source = "<?php $date = new DateTimeImmutable(); $date->modify(modifier: '+1 day'); (new DateTimeImmutable())->format(format: 'Y');";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, name) in [("modifier:", "$modifier"), ("format:", "$format")] {
        let reason = format!("{name} is declared in PHP's builtin stubs.");
        assert_refused(&mut h, source, needle, "value", &reason).await;
    }
}

#[tokio::test]
async fn runtime_declared_constants_and_class_aliases_are_refused_at_prepare() {
    let source = "<?php define('ZZ_PROBE_A', 1); echo ZZ_PROBE_A; define('de', 2); echo de; class ZzProbeTarget {} class_alias(ZzProbeTarget::class, 'ZzProbeAlias'); new ZzProbeAlias();";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, call) in [
        ("ZZ_PROBE_A;", "define('ZZ_PROBE_A', 1)"),
        ("de;", "define('de', 2)"),
        ("ZzProbeAlias()", "class_alias(ZzProbeTarget::class, 'ZzProbeAlias')"),
    ] {
        let reason = format!("the name is declared at runtime by {call} at a.php:1.");
        assert_refused(&mut h, source, needle, "ZzRenamed", &reason).await;
    }
}

#[tokio::test]
async fn variable_used_as_a_dynamic_method_name_renames_from_every_occurrence() {
    let source = "<?php class Target { function run(): void {} } function f(): void { $name = 'run'; (new Target())->$name(); echo $name; }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for needle in ["$name =", "$name()", "$name;"] {
        let renamed = rename_at(&mut h, "a.php", source, needle, "method").await.unwrap();
        assert_eq!(apply(source, &renamed["changes"][h.url("a.php")]), source.replace("$name", "$method"), "{needle}");
    }
}

#[tokio::test]
async fn incomplete_hierarchy_names_direct_ancestors_as_written() {
    let source = "<?php namespace App;
class Child extends \\Lib\\MissingParent implements MissingB, MissingA { function run(): void {} }
class Sibling implements MissingB, MissingA { function walk(): void {} }
interface Contract extends MissingContract {}
class Implementation implements Contract { function work(): void {} }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, expected) in [
        ("run()", "Child at a.php:2 depends on \\Lib\\MissingParent"),
        ("walk()", "Sibling at a.php:3 depends on MissingB"),
        ("work()", "Implementation at a.php:5 depends on app\\missingcontract"),
    ] {
        let reason = format!("{expected}, which is not declared.");
        assert_refused(&mut h, source, needle, "renamed", &reason).await;
    }
}

#[tokio::test]
async fn vendor_families_are_refused_before_their_vendor_classes_are_checked() {
    let base = "<?php class VendorBase { public function go(int $speed): void {} }
class VendorTaker extends VendorBase { public function go(int $speed): void {} public function move(): void {} }";
    let broken = "<?php class VendorBroken extends VendorBase implements MissingFirst { public function go(int $speed): void {} }
class VendorBroken2 extends VendorBase implements MissingSecond { public function go(int $speed): void {} }";
    let source = "<?php class LocalRunner extends VendorBase { public function go(int $speed): void {} }
function run(LocalRunner $runner): void { $runner->go(speed: 1); }";
    for name in ["renamed", "move"] {
        let (mut h, _vendor) = start_vendored(source, &[("d_base.php", base), ("b_broken.php", broken)]).await;
        for (needle, snippet) in [("go(int", "go"), ("$speed)", "$speed"), ("speed: 1", "$speed")] {
            assert_vendored(&mut h, source, needle, name, snippet, "d_base.php:1").await;
        }
    }
}

#[tokio::test]
async fn project_family_refusals_follow_source_order() {
    let source = "<?php interface Runner { function run(): void; }
class RunnerOne extends MissingOne implements Runner { function run(): void {} }
class RunnerTwo extends MissingTwo implements Runner { function run(): void {} }
class RunnerThree extends MissingThree implements Runner { function run(): void {} }
interface Walker { function walk(): void; }
class WalkerOne implements Walker { function walk(): void {} function stroll(): void {} }
class WalkerTwo implements Walker { function walk(): void {} function stroll(): void {} }
class WalkerThree implements Walker { function walk(): void {} function stroll(): void {} }
interface Mover { function move(): void; }
class MoverOne implements Mover { function move(): void {} function shift(): void {} }
class MoverTwo extends MissingMover implements Mover { function move(): void {} }";
    for _ in 0..2 {
        let mut h = Harness::start(&[("a.php", source)]).await;
        let reason = "RunnerOne at a.php:2 depends on MissingOne, which is not declared.";
        assert_refused(&mut h, source, "run(): void;", "execute", reason).await;
        let reason = "stroll already exists at a.php:6.";
        assert_rename_refused(&mut h, source, "walk(): void;", "stroll", reason).await;
        let reason = "MoverTwo at a.php:11 depends on MissingMover, which is not declared.";
        assert_refused(&mut h, source, "move(): void;", "shift", reason).await;
    }
}

#[tokio::test]
async fn hook_and_anonymous_class_parameters_rename() {
    let source = "<?php final class Person { public int $age { set(int $value) { $this->age = $value; } } }
function counter(): int { $counter = new class { public function bump(int $step): int { return $step + 1; } }; return $counter->bump(step: 2); }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, placeholder, name) in [
        ("$value)", "value", "next"),
        ("$value;", "value", "next"),
        ("$step)", "step", "amount"),
        ("$step +", "step", "amount"),
        ("step: 2", "step", "amount"),
    ] {
        assert_eq!(prepare(&mut h, source, needle).await.unwrap()["placeholder"], placeholder, "{needle}");
        let edit = rename_at(&mut h, "a.php", source, needle, name).await.unwrap();
        let expected = source
            .replace(&format!("${placeholder}"), &format!("${name}"))
            .replace(&format!("{placeholder}: 2"), &format!("{name}: 2"));
        assert_eq!(apply(source, &edit["changes"][h.url("a.php")]), expected, "{needle}");
    }
}

#[tokio::test]
async fn project_methods_that_php_generates_for_an_enum_name_the_enum() {
    let source = "<?php enum Unrelated: int { case One = 1; }
interface WithCases { public static function cases(): array; }
enum Plain implements WithCases { case X; }
interface Fromable { public static function from(int|string $value): static; }
final class Parsed implements Fromable { public static function from(int|string $value): static { return new static(); } }
enum Level: int implements Fromable { case Low = 1; }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, name, enumeration) in
        [("cases(): array", "all", "Plain at a.php:3"), ("$value): static {", "input", "Level at a.php:6")]
    {
        let reason = format!("PHP generates this method for the enum {enumeration}.");
        assert_refused(&mut h, source, needle, name, &reason).await;
    }
}

#[tokio::test]
async fn vendor_refusals_prefer_declarations_that_project_traits_and_interfaces_inherit() {
    let base = "<?php namespace Lib; trait RunTrait { public function run(int $speed): void {} } abstract class Base { use RunTrait; }";
    let sibling = "<?php namespace Lib; class ASibling extends Base { public function run(int $speed): void {} }";
    for source in [
        "<?php trait LocalRun { public function run(int $speed): void {} } final class LocalUser extends \\Lib\\Base { use LocalRun; }",
        "<?php interface LocalRunner { public function run(int $speed): void; } final class LocalImpl extends \\Lib\\Base implements LocalRunner {}",
    ] {
        let (mut h, _vendor) = start_vendored(source, &[("z_base.php", base), ("a_sibling.php", sibling)]).await;
        for (needle, snippet) in [("run(int", "run"), ("$speed)", "$speed")] {
            assert_vendored(&mut h, source, needle, "renamed", snippet, "z_base.php:1").await;
        }
    }
}

#[tokio::test]
async fn variables_used_by_name_at_runtime_are_refused() {
    let source = r#"<?php function named(): array { $alpha = 1; return compact("alpha"); }
function proposed(): array { $alpha = 1; return compact('first', ['second']); }
function extracted(array $row): int { $count = 1; extract($row); return $count; }
function listed(): array { $count = 1; return get_defined_vars(); }
function dynamic(string $name): mixed { $count = 1; return $$name; }
function braced(): mixed { $alpha = 1; $beta = 2; return ${'alpha'}; }
function parameter(int $alpha): array { return compact('alpha'); }
function captured(): callable { $alpha = 1; return function () use ($alpha) { return compact('alpha'); }; }
function evaluated(): mixed { $count = 1; return eval('return $count;'); }"#;
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (needle, construct, line) in [
        ("$alpha = 1; return compact(\"", "compact(\"alpha\")", 1),
        ("$count = 1; extract", "extract($row)", 3),
        ("$count = 1; return get", "get_defined_vars()", 4),
        ("$count = 1; return $$", "$$name", 5),
        ("$name)", "$$name", 5),
        ("$alpha = 1; $beta", "${'alpha'}", 6),
        ("$alpha): array", "compact('alpha')", 7),
        ("$alpha = 1; return function", "compact('alpha')", 8),
        ("$count = 1; return eval", "eval('return $count;')", 9),
    ] {
        let reason = format!("{construct} at a.php:{line} uses variables by name at runtime.");
        assert_refused(&mut h, source, needle, "renamed", &reason).await;
    }
    let needle = "$alpha = 1; return compact('";
    assert_eq!(prepare(&mut h, source, needle).await.unwrap()["placeholder"], "alpha");
    for name in ["first", "second"] {
        let reason = "compact('first', ['second']) at a.php:2 uses variables by name at runtime.";
        assert_rename_refused(&mut h, source, needle, name, reason).await;
    }
    for (needle, name, expected) in [
        (needle, "third", "function proposed(): array { $third = 1;"),
        ("$beta", "gamma", "$gamma = 2; return ${'alpha'};"),
    ] {
        let edit = rename_at(&mut h, "a.php", source, needle, name).await.unwrap();
        let changed = apply(source, &edit["changes"][h.url("a.php")]);
        assert!(changed.contains(expected), "{changed}");
    }
}

#[tokio::test]
async fn implicit_set_hook_value_is_refused() {
    let source = "<?php final class Person { public string $name { set { $this->name = strtoupper($value); } } public string $nick { set => trim($value, ' '); } }";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for needle in ["$value)", "$value, ' '"] {
        let reason = "$value at a.php:1 is the implicit parameter of a set hook.";
        assert_refused(&mut h, source, needle, "v", reason).await;
    }
}
