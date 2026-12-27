#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;
use std::sync::LazyLock;

use mago_allocator::LocalArena;
use mago_analyzer::Analyzer;
use mago_analyzer::analysis_result::AnalysisResult;
use mago_analyzer::external::ExternalAnalysisSession;
use mago_analyzer::external::ExternalAnalyzer;
use mago_analyzer::external::ExternalAnalyzerHandle;
use mago_analyzer::plugin::PluginRegistry;
use mago_analyzer::settings::Settings;
use mago_codex::populator::populate_codebase;
use mago_codex::scanner::scan_program;
use mago_database::file::File;
use mago_database::file::FileType;
use mago_extension::WorkerCommand;
use mago_extension::WorkerPool;
use mago_extension::WorkerPoolOptions;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_prelude::Prelude;
use mago_syntax::parser::parse_file;
use mago_word::WordSet;

static PRELUDE: LazyLock<Prelude> = LazyLock::new(Prelude::build);

const SOURCE: &str = r#"<?php

declare(strict_types=1);

interface Service
{
    public function run(): void;
}

final class Mailer implements Service
{
    public function run(): void {}
}

final class Codes
{
    public const ERROR_IO_FATAL = 1;
    public const ERROR_NET_FATAL = 2;
    public const ERROR_NET_MINOR = 3;
}

/** @type Pair<T> = array{T, T} */
final class Aliases {}

/** @param Codes::ERROR_*_FATAL $code */
function takes_code(int $code): void {}

/**
 * @import-type Pair from Aliases
 *
 * @param Pair<int> $pair
 */
function takes_pair(array $pair): void {}

function rebuild(mixed $value): mixed { return $value; }

function value_of(array $value): mixed { return $value; }

function declared_by(string $function): mixed { return $function; }

/**
 * @param decimal-int-string $decimal
 * @param non-decimal-int-string $text
 * @param class-string-map<T of Service, T> $services
 * @param array<K of 'a'|'b', array{K}> $keyed
 * @param static-closure(int): string $static
 * @param class-string<Service> $class
 */
function types(string $decimal, string $text, array $services, array $keyed, Closure $static, string $class): void
{
    Mago\confirm(rebuild($decimal), 'decimal-int-string');
    Mago\confirm(rebuild($text), 'non-decimal-int-string');
    Mago\confirm(rebuild($services), 'class-string-map<T of Service, T>');
    Mago\confirm(rebuild($keyed), "array<K of string('a')|string('b'), array{0: K}>");
    Mago\confirm(rebuild($static), '(static-closure(int): string)');

    Mago\confirm(value_of($services), 'Service');
    Mago\confirm(value_of($keyed), "array{0: string('a')|string('b')}");

    if (class_exists($class)) {
        Mago\confirm(rebuild($class), 'class-or-enum-string<Service>');
    }

    Mago\confirm(declared_by('takes_code'), 'int(1)|int(2)');
    Mago\confirm(declared_by('takes_pair'), 'array{0: int, 1: int}');
    value_of($services)->run();
    takes_int(declared_by('takes_pair')[1]);

    takes_pure(rebuild(static fn(int $value): int => $value + 1));
}

function takes_int(int $value): void {}

/** @param pure-callable(int): int $callback */
function takes_pure(callable $callback): void {}
"#;

#[test]
fn types_keep_their_details_when_an_extension_rebuilds_them() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let available = repository.join("vendor/autoload.php").is_file()
        && std::process::Command::new("php").arg("--version").output().is_ok_and(|output| output.status.success());
    assert!(
        available || std::env::var_os("MAGO_REQUIRE_PHP_SDK_TESTS").is_none(),
        "PHP and vendor dependencies are required for the external type test"
    );
    if !available {
        return;
    }

    let command = WorkerCommand::new("php")
        .with_argument(repository.join("composer/tests/Sdk/Fixtures/analyzer-type-rebuild-worker.php"))
        .with_current_directory(repository.clone());
    let pool = WorkerPool::spawn(command, NonZeroUsize::MIN, WorkerPoolOptions::default())
        .expect("failed to start the external analyzer worker pool");
    let external = ExternalAnalyzer::initialize([Arc::new(pool)], PHPVersion::PHP85, false, &[], false)
        .expect("failed to initialize the external analyzer");
    let mut registry = PluginRegistry::with_library_providers();
    registry.set_external_analyzer(Arc::new(ExternalAnalyzerHandle::ready(external)));
    registry.prepare_external_analyzer().expect("failed to prepare the external analyzer");

    let file =
        Arc::new(File::new(Cow::Borrowed(b"src/types.php"), FileType::Host, None, Cow::Borrowed(SOURCE.as_bytes())));
    let arena = LocalArena::new();
    let program = parse_file(&arena, &file);
    assert!(!program.has_errors(), "the type fixture should parse");
    let resolved_names = NameResolver::new(&arena).resolve(program);
    let mut codebase = PRELUDE.metadata.clone();
    codebase.extend(scan_program(&arena, &file, program, &resolved_names, PHPVersion::PHP85));
    let mut symbol_references = PRELUDE.symbol_references.clone();
    populate_codebase(&mut codebase, &mut symbol_references, WordSet::default(), foldhash::HashSet::default());

    let session = ExternalAnalysisSession::from_files([Arc::clone(&file)]);
    let mut settings = Settings::new(PHPVersion::PHP85);
    settings.find_unused_definitions = false;
    settings.find_unused_expressions = false;
    settings.find_unused_parameters = false;
    let analyzer = Analyzer::new(&arena, &file, &resolved_names, &codebase, &registry, settings)
        .with_external_analysis_session(&session);
    let mut result = AnalysisResult::new(symbol_references);
    analyzer.analyze(program, &mut result).expect("analysis with the external analyzer failed");

    let messages = result
        .issues
        .iter()
        .map(|issue| issue.message.to_string())
        .filter(|message| !message.ends_with("as expected."))
        .collect::<Vec<_>>();
    assert!(messages.is_empty(), "unexpected issues: {messages:#?}");
}
