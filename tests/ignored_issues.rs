#![allow(clippy::missing_panics_doc, clippy::unwrap_used)]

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
use mago_database::GlobSettings;
use mago_database::file::File;
use mago_database::file::FileType;
use mago_extension::WorkerCommand;
use mago_extension::WorkerPool;
use mago_extension::WorkerPoolOptions;
use mago_orchestrator::service::analysis::AnalysisService;
use mago_php_version::PHPVersion;
use mago_reporting::CompiledIgnoreSet;
use mago_reporting::IgnoreEntry;
use mago_syntax::settings::ParserSettings;

mod common;

const FIRST: &str = "<?php\n\nfinal class Marker {}\n\nfunction first(int $value): string\n{\n    return $value;\n}\n";
const SECOND: &str = "<?php\n\nfunction second(int $value): string\n{\n    return $value;\n}\n\n// @mago-expect analysis:non-existent-function\nmissing();\n";

fn analyze(registry: PluginRegistry, ignore: &[IgnoreEntry]) -> Vec<String> {
    let mut database = Database::new(common::database_configuration("/ignored-issues", vec![Cow::Borrowed(b"src")]));
    for (name, contents) in [("src/first.php", FIRST), ("src/second.php", SECOND)] {
        database.add(File::new(
            Cow::Borrowed(name.as_bytes()),
            FileType::Host,
            None,
            Cow::Borrowed(contents.as_bytes()),
        ));
    }

    let service = AnalysisService::new(
        database.read_only(),
        CodebaseMetadata::new(),
        SymbolReferences::new(),
        Settings::new(PHPVersion::PHP85),
        ParserSettings::default(),
        false,
        Arc::new(registry),
    )
    .with_ignore_set(Arc::new(CompiledIgnoreSet::compile(ignore, GlobSettings::default())));

    let mut issues = service
        .run_issues()
        .unwrap()
        .iter()
        .map(|issue| {
            let file = issue.primary_span().unwrap().file_id;
            let name = if file == mago_database::file::FileId::new(b"src/first.php") { "first" } else { "second" };
            match issue.code.as_deref() {
                Some("issue-count-proof/issue-count") => issue.message.to_string(),
                code => format!("{name}: {}", code.unwrap_or_default()),
            }
        })
        .collect::<Vec<_>>();
    issues.sort();

    issues
}

#[test]
fn ignored_issues_of_a_file_are_dropped_with_its_result() {
    let everywhere = [IgnoreEntry::Code("invalid-return-statement".to_owned())];
    let scoped =
        [IgnoreEntry::Scoped { code: "invalid-return-statement".to_owned(), paths: vec!["src/first.php".to_owned()] }];

    assert_eq!(
        analyze(PluginRegistry::with_library_providers(), &[]),
        ["first: invalid-return-statement", "second: invalid-return-statement"]
    );
    assert!(analyze(PluginRegistry::with_library_providers(), &everywhere).is_empty());
    assert_eq!(analyze(PluginRegistry::with_library_providers(), &scoped), ["second: invalid-return-statement"]);
}

#[test]
fn hooks_after_the_analysis_receive_ignored_issues() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
    if !common::php_sdk_is_available(repository, "the ignored issues test") {
        return;
    }

    let command = WorkerCommand::new("php")
        .with_argument(repository.join("composer/tests/Sdk/Fixtures/analyzer-issue-count-worker.php"))
        .with_current_directory(repository);
    let pool = WorkerPool::spawn(command, NonZeroUsize::MIN, WorkerPoolOptions::default()).unwrap();
    let external = ExternalAnalyzer::initialize([Arc::new(pool)], PHPVersion::PHP85, false, &[], false).unwrap();
    let mut registry = PluginRegistry::with_library_providers();
    registry.set_external_analyzer(Arc::new(ExternalAnalyzerHandle::ready(external)));

    let ignore = [
        IgnoreEntry::Code("invalid-return-statement".to_owned()),
        IgnoreEntry::Code("non-existent-function".to_owned()),
    ];
    assert_eq!(
        analyze(registry, &ignore),
        ["The final hook received 2 issues.", "first: invalid-return-statement", "second: invalid-return-statement",]
    );
}
