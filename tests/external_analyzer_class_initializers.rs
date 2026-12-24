#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;

use mago_analyzer::external::ExternalAnalyzer;
use mago_analyzer::external::ExternalAnalyzerHandle;
use mago_analyzer::plugin::PluginRegistry;
use mago_analyzer::settings::Settings;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::reference::SymbolReferences;
use mago_database::Database;
use mago_database::file::File;
use mago_database::file::FileType;
use mago_extension::WorkerCommand;
use mago_extension::WorkerPool;
use mago_extension::WorkerPoolOptions;
use mago_orchestrator::service::incremental_analysis::IncrementalAnalysisService;
use mago_php_version::PHPVersion;
use mago_syntax::settings::ParserSettings;

mod common;

const SOURCE: &str = r"<?php

declare(strict_types=1);

#[Attribute(Attribute::TARGET_METHOD)]
final class FrameworkBefore {}

abstract class FrameworkTestCase {}

trait SharedSetup
{
    #[FrameworkBefore]
    private function prepareShared(): void
    {
        $this->value = 'trait';
    }
}

final class SetUpTest extends FrameworkTestCase
{
    private string $value;

    protected function setUp(): void
    {
        $this->value = 'set up';
    }

    public function read(): string
    {
        return $this->value;
    }
}

final class BeforeTest extends FrameworkTestCase
{
    private string $value;

    #[FrameworkBefore]
    public function prepare(): void
    {
        $this->value = 'before';
    }

    public function read(): string
    {
        return $this->value;
    }
}

final class TraitTest extends FrameworkTestCase
{
    use SharedSetup;

    private string $value;

    public function read(): string
    {
        return $this->value;
    }
}

abstract class PrivateBeforeBase extends FrameworkTestCase
{
    protected string $value;

    #[FrameworkBefore]
    private function prepareBase(): void
    {
        $this->value = 'private';
    }
}

final class ParentPrivateTest extends PrivateBeforeBase
{
    public function read(): string
    {
        return $this->value;
    }
}
";

#[test]
fn declarative_class_initializers_initialize_properties_without_callbacks() -> Result<(), Box<dyn std::error::Error>> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
    if !common::php_sdk_is_available(repository, "the external analyzer class initializer test") {
        return Ok(());
    }

    let command = WorkerCommand::new("php")
        .with_argument(repository.join("composer/tests/Sdk/Fixtures/analyzer-class-initializer-worker.php"))
        .with_current_directory(repository);
    let pool = WorkerPool::spawn(command, NonZeroUsize::MIN, WorkerPoolOptions::default())?;
    let external = ExternalAnalyzer::initialize([Arc::new(pool)], PHPVersion::PHP85, false, &[], false)?;
    let mut registry = PluginRegistry::with_library_providers();
    registry.set_external_analyzer(Arc::new(ExternalAnalyzerHandle::ready(external)));

    let configuration = common::database_configuration("/class-initializer-proof", vec![Cow::Borrowed(b"src")]);
    let mut database = Database::new(configuration);
    database.add(File::new(
        Cow::Borrowed(b"src/class-initializers.php"),
        FileType::Host,
        None,
        Cow::Borrowed(SOURCE.as_bytes()),
    ));

    let mut settings = Settings::new(PHPVersion::PHP85);
    settings.check_property_initialization = true;
    settings.find_unused_definitions = false;
    settings.find_unused_expressions = false;
    settings.find_unused_parameters = false;
    let mut service = IncrementalAnalysisService::new(
        database.read_only(),
        CodebaseMetadata::new(),
        SymbolReferences::new(),
        settings,
        ParserSettings::default(),
        Arc::new(registry),
    );

    let result = service.analyze()?;
    let missing_constructors = result
        .issues
        .iter()
        .filter(|issue| issue.code.as_deref() == Some("missing-constructor"))
        .map(|issue| issue.message.as_ref())
        .collect::<Vec<_>>();

    assert_eq!(
        missing_constructors.len(),
        1,
        "only the private parent initializer should not count: {missing_constructors:#?}"
    );
    assert!(missing_constructors[0].contains("ParentPrivateTest"));

    Ok(())
}
