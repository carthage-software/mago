#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;

use mago_allocator::LocalArena;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::populator::populate_codebase;
use mago_codex::reference::SymbolReferences;
use mago_codex::scanner::scan_program;
use mago_codex::signature_builder::build_file_signature;
use mago_database::Database;
use mago_database::DatabaseConfiguration;
use mago_database::file::File;
use mago_database::file::FileType;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_syntax::parser::parse_file;

use crate::Excludes;
use crate::Features;
use crate::Server;
use crate::Settings;
use crate::Suppressions;

pub const NO_FEATURES: Features = Features { analyzer: false, linter: false, formatter: false };

pub fn settings(features: Features) -> Settings {
    let php_version = PHPVersion::PHP85;
    Settings {
        php_version,
        features,
        parser: mago_syntax::settings::ParserSettings::default(),
        analyzer: mago_analyzer::settings::Settings { version: php_version, ..Default::default() },
        linter: mago_linter::settings::Settings { php_version, ..Default::default() },
        formatter: mago_formatter::settings::FormatSettings::default(),
        plugin_registry: Arc::new(mago_analyzer::plugin::PluginRegistry::new()),
        guard: None,
        fallback_registry: None,
        external_linter: None,
        excludes: Excludes::default(),
        suppressions: Suppressions::default(),
    }
}

/// A server for one in-memory file that nothing has analyzed yet.
pub fn unanalyzed(name: &'static str, source: &str, features: Features) -> Server {
    let mut database = Database::new(DatabaseConfiguration::new(Path::new("/"), vec![], vec![], vec![], vec![]));
    database.add(File::ephemeral(name.as_bytes().into(), source.as_bytes().to_vec().into()));
    Server::new(database, CodebaseMetadata::new(), SymbolReferences::new(), settings(features))
}

/// A server that knows the symbols of these files without an analysis.
pub fn scanned(files: &[(&str, &str, FileType)], features: Features) -> Server {
    let mut database = Database::new(DatabaseConfiguration::new(Path::new("/"), vec![], vec![], vec![], vec![]));
    let mut codebase = CodebaseMetadata::new();
    for (name, source, file_type) in files {
        let file = File::new(name.as_bytes().to_vec().into(), *file_type, None, source.as_bytes().to_vec().into());
        let arena = LocalArena::new();
        let program = parse_file(&arena, &file);
        assert!(!program.has_errors(), "{source}");
        let names = NameResolver::new(&arena).resolve(program);
        let mut scanned = scan_program(&arena, &file, program, &names, PHPVersion::PHP85);
        scanned.set_file_signature(file.id, build_file_signature(&file, program, &names));
        codebase.extend(scanned);
        database.add(file);
    }
    let mut references = SymbolReferences::new();
    populate_codebase(&mut codebase, &mut references, mago_word::WordSet::default(), foldhash::HashSet::default());
    Server::new(database, codebase, references, settings(features))
}
