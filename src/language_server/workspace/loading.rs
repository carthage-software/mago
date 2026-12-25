use std::borrow::Cow;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use clap::ColorChoice;

use mago_analyzer::external::ExternalAnalyzer;
use mago_analyzer::external::ExternalAnalyzerHandle;
use mago_analyzer::plugin::create_registry_with_plugins;
use mago_database::DatabaseConfiguration;
use mago_database::DatabaseReader;
use mago_database::exclusion::Exclusion;
use mago_database::file::FileType;
use mago_database::git::GitIgnores;
use mago_database::loader::DatabaseLoader;
use mago_database::membership::WorkspaceMatcher;
use mago_guard::ArchitecturalGuard;
use mago_linter::external::ExternalLinter;
use mago_linter::integration::IntegrationSet;
use mago_linter::settings::Settings as LinterSettings;
use mago_prelude::Prelude;
use mago_reporting::CompiledIgnoreSet;
use mago_reporting::baseline::Baseline;
use mago_server::Excludes;
use mago_server::Features;
use mago_server::GuardContext;
use mago_server::Server;
use mago_server::Settings as ServerSettings;
use mago_server::Suppressions;
use mago_server::workspace::Workspace;
use mago_server::workspace::directory_aliases::DirectoryAliases;

use crate::baseline::unserialize_baseline;
use crate::config::Configuration;
use crate::config::LoadOptions;
use crate::config::language_server::LanguageServerConfiguration;
use crate::error::Error;
use crate::extensions::initialize_external_analyzer;
use crate::extensions::initialize_external_extensions;
use crate::extensions::initialize_external_linter;
use crate::extensions::warn_about_unregistered_rules;
use crate::language_server::ServerConfig;
use crate::language_server::diagnostic_cache::DiagnosticCache;
use crate::language_server::sources::SourceFiles;
use crate::language_server::state::WorkspaceState;
use crate::language_server::workspace::RestartTriggers;
use crate::prelude::BuiltinSymbols;

pub fn build_workspace(
    folder: PathBuf,
    server_config: &ServerConfig,
    report: impl Fn(String),
) -> Result<WorkspaceState, String> {
    build(folder, server_config, false, report)
}

/// Load a workspace again. An invalid configuration fails instead of falling back to the launch one.
pub fn rebuild_workspace(
    folder: PathBuf,
    server_config: &ServerConfig,
    report: impl Fn(String),
) -> Result<WorkspaceState, String> {
    build(folder, server_config, true, report)
}

pub fn workspace_providers(folder: &Path, server_config: &ServerConfig) -> LanguageServerConfiguration {
    workspace_root(folder)
        .ok()
        .and_then(|root| {
            let config_file = find_workspace_config_file(&root, server_config);
            resolve_workspace_configuration(&root, config_file.as_deref(), server_config).ok()
        })
        .map_or_else(
            || server_config.configuration.language_server.clone(),
            |configuration| configuration.language_server,
        )
}

fn workspace_root(folder: &Path) -> Result<PathBuf, String> {
    let root = dunce::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    Ok(SourceFiles::workspace_for_cached_path(&root)?.unwrap_or(root))
}

fn build(
    folder: PathBuf,
    server_config: &ServerConfig,
    strict: bool,
    report: impl Fn(String),
) -> Result<WorkspaceState, String> {
    let root = workspace_root(&folder)?;
    report(format!("reading {}", root.file_name().unwrap_or(root.as_os_str()).to_string_lossy()));
    let config_file = find_workspace_config_file(&root, server_config);
    let configuration = match resolve_workspace_configuration(&root, config_file.as_deref(), server_config) {
        Ok(configuration) => configuration,
        Err(err) if strict => return Err(format!("load configuration: {err}")),
        Err(err) => {
            tracing::warn!(
                root = %root.display(),
                error = %err,
                "failed to load workspace configuration; inheriting launch defaults",
            );
            server_config.configuration.clone()
        }
    };
    let Prelude { database: prelude_db, metadata, symbol_references } = crate::prelude::load();

    let parser_settings = configuration.parser.to_settings();
    let analyzer_settings = configuration.analyzer.to_settings(configuration.php_version, ColorChoice::Never, false);
    let glob = configuration.source.glob.to_database_settings();
    let linter_settings = LinterSettings {
        php_version: configuration.php_version,
        integrations: IntegrationSet::from_slice(&configuration.linter.integrations),
        rules: configuration.linter.rules.clone(),
        glob,
    };

    let db_configuration = build_database_configuration(&root, &configuration);
    let mut matcher = WorkspaceMatcher::from_configuration(&db_configuration)
        .map_err(|err| format!("compile source matcher: {err}"))?;
    let mut loader = DatabaseLoader::new(db_configuration).with_database(prelude_db);
    let uses_git = config_file.is_none() && uses_git_ignores(&configuration);
    let git = if uses_git { GitIgnores::discover(&root).map(Arc::new) } else { None };
    if let Some(ignores) = &git {
        matcher = matcher.with_git_ignores(Arc::clone(ignores));
        loader = loader.with_git_ignores(Arc::clone(ignores));
    }
    let features =
        Features { analyzer: server_config.analyzer, linter: server_config.linter, formatter: server_config.formatter };
    let mut warnings = Vec::new();
    let (extensions, loaded) =
        rayon::join(|| start_extensions(&configuration, features), || loader.load_with_directory_symlinks());
    let (external_linter, external_analyzer) = match extensions {
        Ok(extensions) => extensions,
        Err(err) if strict => return Err(format!("start extension hosts: {err}")),
        Err(err) => {
            warnings.push(format!("extension hosts are off, because they did not start: {err}"));
            (None, None)
        }
    };
    let (mut database, directory_symlinks) = loaded.map_err(|err| format!("load database: {err}"))?;
    let directory_aliases = DirectoryAliases::new(directory_symlinks, &matcher);

    let create_registry = || {
        create_registry_with_plugins(&configuration.analyzer.plugins, configuration.analyzer.disable_default_plugins)
    };
    let mut plugin_registry = create_registry();
    let fallback_registry = external_analyzer.map(|analyzer| {
        for stub in analyzer.initialization_files() {
            database.add(stub);
        }
        plugin_registry.set_external_analyzer(Arc::new(ExternalAnalyzerHandle::ready(analyzer)));
        Arc::new(create_registry())
    });

    let tool_excludes = |patterns: &[String]| {
        matcher.exclusions(&exclusions(&root, patterns), glob).map_err(|err| format!("compile excludes: {err}"))
    };
    let excludes = Excludes {
        analyzer: tool_excludes(&configuration.analyzer.excludes)?,
        linter: tool_excludes(&configuration.linter.excludes)?,
        formatter: tool_excludes(&configuration.formatter.excludes)?,
    };

    let guard_settings = &configuration.guard.settings;
    let guarded = server_config.guard
        && (guard_settings.should_run_perimeter() == Some(true)
            || guard_settings.should_run_structural() == Some(true));
    let guard = if guarded {
        Some(GuardContext {
            guard: ArchitecturalGuard::new(guard_settings.clone()),
            symbols: Arc::new(BuiltinSymbols),
            excludes: tool_excludes(&configuration.guard.excludes)?,
        })
    } else {
        None
    };
    let mut baseline =
        |path: &Option<PathBuf>, enabled| load_baseline(path.as_deref().filter(|_| enabled)?, &mut warnings);
    let suppressions = Suppressions {
        analyzer_ignores: CompiledIgnoreSet::compile(&configuration.analyzer.ignore, glob),
        analyzer_baseline: baseline(&configuration.analyzer.baseline, features.analyzer),
        // The syntax and semantic issues of files the analyzer skips follow it, even without the linter.
        linter_baseline: baseline(&configuration.linter.baseline, true),
        guard_baseline: baseline(&configuration.guard.baseline, guarded),
    };

    let settings = ServerSettings {
        php_version: configuration.php_version,
        features,
        parser: parser_settings,
        analyzer: analyzer_settings,
        linter: linter_settings,
        formatter: configuration.formatter.settings,
        guard,
        plugin_registry: Arc::new(plugin_registry),
        fallback_registry,
        external_linter,
        excludes,
        suppressions,
    };

    let mut server = Server::new(database, metadata, symbol_references, settings);
    server.warnings = warnings;
    analyze_workspace(&mut server, report)?;

    let sources = SourceFiles::new(&root);
    let restart =
        RestartTriggers::new(&root, &configuration, git, uses_git, server_config.configuration.config_file_is_explicit);
    let mut core = Workspace::new(folder, root, server, matcher);
    core.directory_aliases = directory_aliases;
    core.set_source_root(sources.root().to_path_buf());
    let workspace = WorkspaceState { core, sources, configuration, diagnostics: DiagnosticCache::default(), restart };

    Ok(workspace)
}

/// Start the extension hosts for the tools that run.
fn start_extensions(
    configuration: &Configuration,
    features: Features,
) -> Result<(Option<ExternalLinter>, Option<ExternalAnalyzer>), String> {
    let Configuration { extension_hosts: hosts, analyzer, linter, php_version, threads, .. } = configuration;
    let (strict_arithmetic, plugins) = (analyzer.strict_arithmetic, &analyzer.plugins);
    let no_defaults = analyzer.disable_default_plugins;
    let (mut external_linter, external_analyzer) = match (features.linter, features.analyzer) {
        (true, true) => {
            initialize_external_extensions(hosts, *php_version, strict_arithmetic, *threads, plugins, no_defaults)
                .map_err(|err| err.to_string())?
                .unzip()
        }
        (true, false) => {
            (initialize_external_linter(hosts, *php_version, *threads).map_err(|err| err.to_string())?, None)
        }
        (false, true) => (
            None,
            initialize_external_analyzer(hosts, *php_version, strict_arithmetic, *threads, plugins, no_defaults)
                .map_err(|err| err.to_string())?,
        ),
        (false, false) => (None, None),
    };

    if let Some(external_linter) = &mut external_linter {
        external_linter
            .configure(&linter.rules.extensions, configuration.source.glob.to_database_settings())
            .map_err(|err| err.to_string())?;
    }
    if features.linter {
        warn_about_unregistered_rules(&linter.rules, external_linter.as_ref());
    }

    Ok((external_linter, external_analyzer))
}

/// As on the command line, a baseline that cannot be read hides nothing.
fn load_baseline(path: &Path, warnings: &mut Vec<String>) -> Option<Baseline> {
    match unserialize_baseline(path) {
        Ok((baseline, _)) => Some(baseline),
        Err(err) => {
            warnings.push(format!("cannot read the baseline {}: {err}", path.display()));
            None
        }
    }
}

fn analyze_workspace(server: &mut Server, report: impl Fn(String)) -> Result<(), String> {
    let files = server.database().files().filter(|file| file.file_type == FileType::Host).count();
    report(format!("analyzing {files} files"));
    let started = Instant::now();
    server.analyze().map_err(|err| format!("initial analyze: {err}"))?;
    tracing::info!(
        elapsed = ?started.elapsed(),
        issues = server.analyzer_issues().map(|issues| issues.len()).sum::<usize>(),
        "analyzer pass complete",
    );
    if server.reports_file_diagnostics() {
        report(format!("checking {files} files"));
        let started = Instant::now();
        server.refresh_all_host_analyses();
        tracing::info!(
            elapsed = ?started.elapsed(),
            files = server.analyses().count(),
            issues = server.lint_issues().map(|issues| issues.len()).sum::<usize>(),
            "file analysis pass complete",
        );
    }
    Ok(())
}

/// Resolve the configuration for a workspace folder.
///
/// If the folder has its own `mago.{toml,json,yaml,yml}`, that file is loaded
/// with the launch options (no global `~/.config` fallback search, so the result
/// depends only on the workspace). Otherwise, and always under `--config`, the
/// launch-time configuration is inherited, read again from its file when it has one.
/// Relative paths in a `--config` file start at the workspace.
fn resolve_workspace_configuration(
    root: &Path,
    config_file: Option<&Path>,
    server_config: &ServerConfig,
) -> Result<Configuration, Error> {
    match config_file {
        Some(file) => LoadOptions {
            workspace: Some(root.to_path_buf()),
            file: Some(file.to_path_buf()),
            no_version_check: true,
            ..server_config.launch.clone()
        }
        .load(),
        None if server_config.launch.file.is_some() => {
            LoadOptions { workspace: Some(root.to_path_buf()), ..server_config.launch.clone() }.load()
        }
        None if server_config.configuration.config_file.is_some() => server_config.launch.load(),
        None => Ok(server_config.configuration.clone()),
    }
}

/// Without a project configuration, sources Git ignores load as dependencies.
fn uses_git_ignores(configuration: &Configuration) -> bool {
    let source = &configuration.source;
    !configuration.config_file_is_explicit && source.paths.is_empty() && source.includes.is_empty()
}

/// The workspace's own configuration file, found the way `mago` finds a project's. `--config` rules it out.
fn find_workspace_config_file(root: &Path, server_config: &ServerConfig) -> Option<PathBuf> {
    if server_config.configuration.config_file_is_explicit {
        return None;
    }
    Configuration::find_project_config_file(root).map(|(file, _)| file)
}

fn build_database_configuration(root: &Path, configuration: &Configuration) -> DatabaseConfiguration<'static> {
    let source = &configuration.source;
    let workspace = Cow::<'static, Path>::Owned(root.to_path_buf());

    // No `[source].paths`: fall back to scanning the workspace root, the
    // same default behaviour `mago lint` / `mago analyze` rely on.
    let paths: Vec<Cow<'static, [u8]>> = if source.paths.is_empty() {
        vec![Cow::Owned(root.to_string_lossy().into_owned().into_bytes())]
    } else {
        source.paths.iter().cloned().map(|s| Cow::<'static, [u8]>::Owned(s.into_bytes())).collect()
    };

    let includes: Vec<Cow<'static, [u8]>> =
        source.includes.iter().cloned().map(|s| Cow::<'static, [u8]>::Owned(s.into_bytes())).collect();
    let extensions: Vec<Cow<'static, [u8]>> = if source.extensions.is_empty() {
        vec![Cow::Borrowed(b"php")]
    } else {
        source.extensions.iter().cloned().map(|s| Cow::<'static, [u8]>::Owned(s.into_bytes())).collect()
    };

    DatabaseConfiguration {
        workspace,
        paths,
        includes,
        excludes: exclusions(root, &source.excludes),
        extensions,
        patches: source.patches.iter().cloned().map(|path| Cow::Owned(path.into_bytes())).collect(),
        glob: source.glob.to_database_settings(),
    }
}

fn exclusions(root: &Path, patterns: &[String]) -> Vec<Exclusion<'static>> {
    patterns
        .iter()
        .map(|pattern| {
            if pattern.contains('*') {
                if let Some(stripped) = pattern.strip_prefix("./") {
                    Exclusion::Pattern(Cow::Owned(root.join(stripped).to_string_lossy().into_owned()))
                } else {
                    Exclusion::Pattern(Cow::Owned(pattern.clone()))
                }
            } else {
                let path = PathBuf::from(pattern);
                let path = if path.is_absolute() { path } else { root.join(path) };
                Exclusion::Path(Cow::Owned(dunce::canonicalize(&path).unwrap_or(path)))
            }
        })
        .collect()
}
