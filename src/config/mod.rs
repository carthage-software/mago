//! Configuration management for Mago CLI.
//!
//! Configuration is loaded by reading at most one config file (TOML/YAML/JSON), recursively
//! resolving its `extends` chain, merging the layers, and finally applying environment
//! variable + CLI overrides for the small set of top-level scalars.
//!
//! # File discovery
//!
//! - When `--config <path>` is given, that exact file is loaded. Format is detected from the
//!   extension; unrecognised extensions are an error.
//! - Otherwise, the loader looks in the workspace directory for
//!   `mago.{toml,yaml,yml,json}` and then `mago.dist.{toml,yaml,yml,json}`.
//!   If neither is present, it looks for `mago.{toml,yaml,yml,json}` only in:
//!   1. `$XDG_CONFIG_HOME`.
//!   2. `~/.config`.
//!   3. `~`.
//!      The first match wins; workspace beats global. If nothing is found, built-in defaults
//!      are used.
//! - Within a directory, format precedence is `toml > yaml > yml > json`.
//!
//! # `extends`
//!
//! A config file may opt to inherit from one or more other files via a top-level `extends`
//! directive:
//!
//! ```toml
//! extends = "vendor/some-org/some-pkg/mago.toml"        # single file
//! extends = ["base.toml", "configs/strict.json"]         # multiple, applied in order
//! extends = ["../shared"]                                # directory: looks for mago.{toml,yaml,yml,json}
//! extends = "composer:some-org/some-pkg"                 # installed Composer package, as a directory
//! extends = "composer:some-org/some-pkg/strict.toml"     # file inside an installed Composer package
//! ```
//!
//! - Paths are absolute or relative; relative paths resolve **against the directory of the
//!   file declaring the `extends`**, not against cwd. This is important when `--config
//!   path/to/foo.toml` declares `extends = "bar.toml"` — `bar.toml` is resolved next to
//!   `foo.toml`.
//! - File entries must exist and have a recognised extension.
//! - Directory entries are searched for a `mago.{toml,yaml,yml,json}` file; if none is
//!   found, the entry is skipped with a warning.
//! - In a `composer:` entry (`composer:vendor/name`), the prefix is followed by the name of an
//!   installed Composer package. The package is looked up in the `installed.json` of each
//!   vendor directory from the declaring file's directory upward. Its `install-path` comes
//!   from the first one with the package in it. A directory whose `composer.json` has the
//!   package's name is the package itself. The rest of the entry is a path inside the
//!   package. Every other entry is a path.
//! - Cycles are detected via canonical-path tracking and surface as a clean error.
//!
//! # Merge semantics
//!
//! Layers are merged later-wins. For each top-level key:
//! - **Tables / objects**: deep-merged recursively.
//! - **Arrays** (e.g. `source.excludes`): concatenated, parent first.
//! - **Positional arrays** (`extension-hosts.<name>.command`): child replaces parent, since
//!   appending to an argv produces a different command rather than a merged one.
//! - **Scalars**: child overwrites parent.
//!
//! Before a layer is merged, `%dir%` in its `extension-hosts.<name>` `command` elements,
//! `working-directory` and `environment` values is replaced with the absolute directory of
//! that layer's file, so a worker script kept next to a shared file can be started from that
//! file's command.
//!
//! All layers parse into a generic `serde_json::Value` tree. The merged tree is deserialized
//! into [`Configuration`] exactly once, so schema validation runs a single time regardless
//! of chain depth.
//!
//! # Effective precedence (lowest → highest)
//!
//! 1. Built-in defaults (via `#[serde(default)]` on every field).
//! 2. Each layer reachable through `extends`, applied in declared order; transitively
//!    each parent's own `extends` is fully resolved before the parent's keys apply.
//! 3. The owning file's own keys.
//! 4. Environment variables (top-level scalars only — see below).
//! 5. CLI overrides (e.g. `--php-version`, `--threads`).
//!
//! # Environment variables
//!
//! Mago officially recognises only the following top-level overrides. Anything else
//! prefixed `MAGO_` is reserved for internal use and may be silently ignored:
//!
//! - `MAGO_PHP_VERSION` → `php-version`
//! - `MAGO_THREADS` → `threads`
//! - `MAGO_STACK_SIZE` → `stack-size`
//! - `MAGO_ALLOW_UNSUPPORTED_PHP_VERSION` → `allow-unsupported-php-version`
//! - `MAGO_NO_VERSION_CHECK` → `no-version-check`
//! - `MAGO_EDITOR_URL` → `editor-url`
//!
//! For anything deeper, edit the config file.
//!
//! # Normalization and validation
//!
//! After loading, the configuration is normalized:
//!
//! - Thread count defaults to logical CPU count if zero.
//! - Stack size is clamped between minimum and maximum bounds.
//! - PHP version compatibility is validated against the supported range.
//! - Source paths are resolved and validated.

use std::collections::BTreeMap;
use std::collections::HashSet;
use std::env::home_dir;
use std::fmt::Debug;
use std::path::Path;
use std::path::PathBuf;

// Note: format detection + parsing is handled by `ConfigFormat` below; we no longer route
// through the `config` crate, which added ~1.5ms of intermediate-Value-tree overhead.
use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;

use mago_php_version::PHPVersion;
use serde::de::IgnoredAny;
use serde_json::Value;

use crate::config::analyzer::AnalyzerConfiguration;
use crate::config::composer::COMPOSER_PREFIX;
use crate::config::composer::resolve_composer_entry;
use crate::config::extension::ExtensionHostConfiguration;
use crate::config::formatter::FormatterConfiguration;
use crate::config::guard::GuardConfiguration;
use crate::config::language_server::LanguageServerConfiguration;
use crate::config::linter::LinterConfiguration;
use crate::config::parser::ParserConfiguration;
use crate::config::source::SourceConfiguration;
use crate::config::twig::TwigConfiguration;
use crate::consts::*;
use crate::error::Error;
use crate::version_check::VersionDriftFailLevel;

pub mod analyzer;
mod composer;
pub mod extension;
pub mod formatter;
pub mod guard;
pub mod language_server;
pub mod linter;
pub mod parser;
pub mod source;
pub mod twig;
pub mod twig_formatter;
pub mod twig_linter;

/// Default value for threads configuration field.
fn default_threads() -> usize {
    *LOGICAL_CPUS
}

/// Default value for stack_size configuration field.
fn default_stack_size() -> usize {
    DEFAULT_STACK_SIZE
}

/// Default value for php_version configuration field.
fn default_php_version() -> PHPVersion {
    DEFAULT_PHP_VERSION
}

/// Default value for source configuration field.
fn default_source_configuration() -> SourceConfiguration {
    SourceConfiguration::from_workspace(CURRENT_DIR.clone())
}

// Pre-baked env-var names. Keeps the prefix in sync with `ENVIRONMENT_PREFIX` (see assertion
// below) without paying for `format!` allocations on every load.
const ENV_PHP_VERSION: &str = "MAGO_PHP_VERSION";
const ENV_THREADS: &str = "MAGO_THREADS";
const ENV_STACK_SIZE: &str = "MAGO_STACK_SIZE";
const ENV_ALLOW_UNSUPPORTED_PHP_VERSION: &str = "MAGO_ALLOW_UNSUPPORTED_PHP_VERSION";
const ENV_NO_VERSION_CHECK: &str = "MAGO_NO_VERSION_CHECK";
const ENV_EDITOR_URL: &str = "MAGO_EDITOR_URL";

const _: () = {
    // Compile-time guard: if anyone changes `ENVIRONMENT_PREFIX`, this file must be updated
    // too. We do a byte-by-byte comparison since `&str` equality isn't const-stable yet.
    let bytes = ENVIRONMENT_PREFIX.as_bytes();

    assert!(bytes.len() == 4 && bytes[0] == b'M' && bytes[1] == b'A' && bytes[2] == b'G' && bytes[3] == b'O');
};

/// Shape of the top-level `extends` directive, for the published JSON schema only.
///
/// Either one parent layer or a list of them, applied left to right.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
enum ExtendsDirective {
    One(String),
    Many(Vec<String>),
}

/// The main configuration structure for Mago CLI.
///
/// Aggregates all settings: top-level scalars (`php-version`, `threads`, …) plus
/// service-specific sub-configurations (linter, analyzer, formatter, guard, parser).
///
/// Loaded by [`Configuration::load`]; see the [module-level documentation](self) for the
/// full precedence order and `extends` semantics. Strict validation via
/// `deny_unknown_fields` catches typos early (note that the `extends` directive itself is
/// stripped from each layer before deserialization, so it never trips the strict check).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Configuration {
    #[serde(rename = "$schema", skip_serializing)]
    #[schemars(rename = "$schema", with = "Option<String>", !skip_serializing)]
    _schema: Option<IgnoredAny>,
    /// Configuration layers this file inherits from.
    ///
    /// Declared for the published JSON schema only, which is
    /// `additionalProperties: false`. [`extract_extends`] strips the directive
    /// from every layer, so this field is never populated.
    #[serde(default, rename = "extends", skip_serializing)]
    #[schemars(rename = "extends", with = "Option<ExtendsDirective>", !skip_serializing)]
    _extends: Option<IgnoredAny>,
    /// The mago version this project is pinned to.
    ///
    /// Accepts three pin levels:
    ///
    /// - `"1"`: major pin; any `1.x.y` satisfies it. `mago init` emits this
    ///   by default. Minor/patch drift within major 1 is a warning; a bump to
    ///   `2.x` is a hard error.
    /// - `"1.19"`: minor pin; any `1.19.y` satisfies it.
    /// - `"1.19.3"`: exact pin; any drift is a warning, and this is the only
    ///   form that `mago self-update --to-project-version` can target without
    ///   ambiguity.
    ///
    /// Empty / missing is currently a no-op; a future mago release is likely
    /// to start warning when the pin is absent, to prepare projects for 2.0.
    ///
    /// # Compatibility invariant (**do not break**)
    ///
    /// This field's location (top-level) and type (string) are a load-bearing
    /// contract for cross-major config compatibility: a future mago 2.x must
    /// be able to read a mago 1.x `mago.toml` via a permissive top-level TOML
    /// pass, find this field, and refuse to run with
    /// "this config is pinned to mago 1" *before* it ever hits its own strict
    /// schema. That means:
    ///
    /// - never move this field into a `[metadata]` section,
    /// - never rename it,
    /// - never change it from a string,
    /// - never change the pin grammar from `major[.minor[.patch]]`.
    #[serde(default)]
    pub version: Option<String>,

    /// Number of worker threads for parallel processing.
    ///
    /// Controls the thread pool size used by Rayon for parallel operations.
    /// If set to 0, defaults to the number of logical CPUs available.
    /// Can be overridden via `MAGO_THREADS` environment variable or `--threads` CLI flag.
    #[serde(default = "default_threads")]
    pub threads: usize,

    /// Stack size for each worker thread in bytes.
    ///
    /// Determines the maximum stack size allocated for each thread in the thread pool.
    /// Must be between `MINIMUM_STACK_SIZE` and `MAXIMUM_STACK_SIZE`.
    /// If set to 0, uses `MAXIMUM_STACK_SIZE`. Values outside the valid range are
    /// automatically clamped during normalization.
    #[serde(default = "default_stack_size")]
    pub stack_size: usize,

    /// Target PHP version for parsing and analysis.
    ///
    /// Specifies which PHP version to assume when parsing code and performing analysis.
    /// This affects syntax parsing rules, available built-in functions, and type checking.
    /// Can be overridden via `MAGO_PHP_VERSION` environment variable or `--php-version` CLI flag.
    #[serde(default = "default_php_version")]
    pub php_version: PHPVersion,

    /// Whether to allow PHP versions not officially supported by Mago.
    ///
    /// When enabled, Mago will not fail if the specified PHP version is outside the
    /// officially supported range. Use with caution as behavior may be unpredictable.
    /// Can be enabled via `MAGO_ALLOW_UNSUPPORTED_PHP_VERSION` environment variable
    /// or `--allow-unsupported-php-version` CLI flag.
    #[serde(default)]
    pub allow_unsupported_php_version: bool,

    /// Whether to silence the project version drift warning.
    ///
    /// Affects only the minor / patch drift warning emitted when the installed
    /// mago binary does not match the `version` pinned in `mago.toml`. A major
    /// drift is always fatal and is *not* affected by this flag; the whole
    /// point of a major pin is to stop runs across incompatible config schemas.
    ///
    /// Can be enabled via `MAGO_NO_VERSION_CHECK` environment variable or
    /// `--no-version-check` CLI flag.
    #[serde(default)]
    pub no_version_check: bool,

    /// The version-pin drift level at which Mago aborts the run.
    ///
    /// When `mago.toml` pins a `version` and the installed binary drifts from
    /// it, this decides whether Mago warns or fails:
    ///
    /// - `major` (default): only a major drift fails; minor / patch drift warns.
    /// - `minor`: a minor or major drift fails; patch drift warns.
    /// - `patch`: any drift fails.
    ///
    /// A major drift is always fatal regardless of this setting.
    /// `--no-version-check` / `MAGO_NO_VERSION_CHECK` bypasses the check
    /// entirely, including a failure configured here.
    #[serde(default)]
    pub version_drift_fail_level: VersionDriftFailLevel,

    /// Source discovery and workspace configuration.
    ///
    /// Defines the workspace root, source paths to scan, and exclusion patterns.
    /// This configuration determines which PHP files are loaded into the database
    /// for analysis, linting, or formatting.
    #[serde(default = "default_source_configuration")]
    pub source: SourceConfiguration,

    /// External extension host pools keyed by a stable local name.
    ///
    /// Each entry starts a pool of identical worker processes. Every process
    /// advertises the same logical extensions to Mago.
    #[serde(default)]
    pub extension_hosts: BTreeMap<String, ExtensionHostConfiguration>,

    /// Language server settings for this workspace.
    #[serde(default)]
    pub language_server: LanguageServerConfiguration,

    /// Linter service configuration.
    ///
    /// Controls linting behavior, including enabled/disabled rules, rule-specific
    /// settings, and reporting preferences. Defaults to an empty configuration
    /// if not specified in the config file.
    #[serde(default)]
    pub linter: LinterConfiguration,

    /// Parser configuration.
    ///
    /// Controls how PHP code is parsed, including lexer-level settings
    /// like short open tag support. Defaults to standard PHP parsing behavior
    /// if not specified in the config file.
    #[serde(default)]
    pub parser: ParserConfiguration,

    /// Formatter service configuration.
    ///
    /// Defines code formatting style preferences such as indentation, line width,
    /// brace placement, and spacing rules. Defaults to standard formatting settings
    /// if not specified in the config file.
    #[serde(default)]
    pub formatter: FormatterConfiguration,

    /// Settings for the standalone Twig commands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twig: Option<TwigConfiguration>,

    /// Type analyzer service configuration.
    ///
    /// Controls static type analysis behavior, including strictness levels,
    /// inference settings, and type-related rules. Defaults to an empty configuration
    /// if not specified in the config file.
    #[serde(default)]
    pub analyzer: AnalyzerConfiguration,

    /// Guard service configuration for continuous monitoring.
    ///
    /// Defines settings for the guard/watch mode, including file watching behavior,
    /// debouncing, and incremental analysis. Defaults to an empty configuration
    /// if not specified in the config file.
    #[serde(default)]
    pub guard: GuardConfiguration,

    /// Editor URL template for OSC 8 terminal hyperlinks on file paths in diagnostics.
    ///
    /// When set, file paths in diagnostic output become clickable links in terminals
    /// that support OSC 8 hyperlinks (e.g., iTerm2, Wezterm, Kitty, Windows Terminal).
    ///
    /// Supported placeholders:
    /// - `%file%` — absolute file path
    /// - `%rel_file%` — workspace-relative file path
    /// - `%line%` — line number
    /// - `%column%` — column number
    ///
    /// Can be set via `MAGO_EDITOR_URL` environment variable or `editor-url` in `mago.toml`.
    #[serde(default)]
    pub editor_url: Option<String>,

    /// The path to the configuration file that was loaded, if any.
    ///
    /// This is set during configuration loading and is not user-configurable.
    /// It is used by watch mode to monitor the configuration file for changes.
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub config_file: Option<PathBuf>,

    /// Whether the configuration file was explicitly provided via `--config` CLI flag.
    ///
    /// When `true`, the config file path is pinned and won't be re-discovered on reload.
    /// When `false`, the config file is auto-discovered and may change between reloads.
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub config_file_is_explicit: bool,

    /// The canonical path of every loaded layer: the configuration file and each file it extends.
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub config_layers: Vec<PathBuf>,
}

/// The command-line options a configuration is loaded with, kept so it can be loaded again.
#[derive(Debug, Clone, Default)]
pub struct LoadOptions {
    pub workspace: Option<PathBuf>,
    pub file: Option<PathBuf>,
    pub php_version: Option<PHPVersion>,
    pub threads: Option<usize>,
    pub allow_unsupported_php_version: bool,
    pub no_version_check: bool,
    pub no_extensions: bool,
}

impl LoadOptions {
    /// Load the configuration as [`Configuration::load`] does, without extension hosts when they are disabled.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Configuration::load`].
    pub fn load(&self) -> Result<Configuration, Error> {
        let mut configuration = Configuration::load(
            self.workspace.clone(),
            self.file.as_deref(),
            self.php_version,
            self.threads,
            self.allow_unsupported_php_version,
            self.no_version_check,
        )?;

        if self.no_extensions {
            configuration.extension_hosts.clear();
        }

        Ok(configuration)
    }
}

impl Configuration {
    /// Locate, parse, merge (`extends` chain), and normalize the configuration.
    ///
    /// See the [module-level documentation](self) for the full file-discovery, `extends`,
    /// merge, and precedence rules. In short:
    ///
    /// 1. Pick the entry config file: explicit `--config` if given, else search for one.
    /// 2. Recursively load it: each layer's `extends` is resolved (relative to that file's
    ///    directory) and merged before the layer's own keys apply.
    /// 3. Deserialize the merged document into [`Configuration`] once.
    /// 4. Apply env-var overrides for the top-level scalars (`MAGO_PHP_VERSION`, …).
    /// 5. Apply the explicit CLI overrides passed in here.
    /// 6. Normalize (clamp, validate, fill defaults).
    ///
    /// # Arguments
    ///
    /// * `workspace` — workspace directory; defaults to cwd.
    /// * `file` — explicit config file (`--config`); when given, fallback search is skipped.
    /// * `php_version` — CLI override for `php-version`.
    /// * `threads` — CLI override for `threads`.
    /// * `allow_unsupported_php_version` — only forces `true`; never forces `false`.
    /// * `no_version_check` — only forces `true`; never forces `false`. Does not affect
    ///   the fatal behaviour on major-version drift.
    ///
    /// # Errors
    ///
    /// - `ReadConfigFile` / `ParseConfigFile` — I/O or syntax failures on any layer.
    /// - `UnsupportedConfigExtension` — explicit file or `extends` entry has a non-recognised extension.
    /// - `CircularExtends` — `extends` chain visits the same canonical file twice.
    /// - `ExtendsTargetNotFound` — `extends` entry does not exist on disk.
    /// - `ExtendsPackageNotFound` — the package of a `composer:` entry in `extends` isn't installed.
    /// - `InvalidExtendsEntry` — `extends` is not a string or array of strings.
    /// - `EnvVarParse` — an `MAGO_*` env var is set but its value can't be parsed.
    /// - Normalization errors (invalid source paths, etc.).
    pub fn load(
        workspace: Option<PathBuf>,
        file: Option<&Path>,
        php_version: Option<PHPVersion>,
        threads: Option<usize>,
        allow_unsupported_php_version: bool,
        no_version_check: bool,
    ) -> Result<Configuration, Error> {
        let workspace_dir = workspace.clone().unwrap_or_else(|| CURRENT_DIR.to_path_buf());

        let resolved_config_file: Option<(PathBuf, ConfigFormat)>;
        let config_file_is_explicit;
        if let Some(file) = file {
            tracing::debug!("Sourcing configuration from {}.", file.display());

            resolved_config_file = Some((
                file.to_path_buf(),
                ConfigFormat::for_path(file).ok_or_else(|| Error::UnsupportedConfigExtension(file.to_path_buf()))?,
            ));

            config_file_is_explicit = true;
        } else {
            let fallback_roots = [
                std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
                home_dir().map(|h| h.join(".config")),
                home_dir(),
            ];

            resolved_config_file = Self::find_config_files(&workspace_dir, &fallback_roots);
            if let Some((config_file, _)) = &resolved_config_file {
                tracing::debug!("Sourcing configuration from {}.", config_file.display());
            } else {
                tracing::debug!("No configuration file found, using defaults and environment variables.");
            }

            config_file_is_explicit = false;
        }

        let mut layers: HashSet<PathBuf> = HashSet::new();
        let mut configuration: Configuration = if let Some((path, format)) = &resolved_config_file {
            let merged = load_layer(path, *format, &mut layers)?;
            serde_json::from_value::<Configuration>(merged)
                .map_err(|e| Error::ParseConfigFile { path: path.clone(), source: Box::new(e) })?
        } else {
            Configuration::from_workspace(workspace_dir.clone())
        };

        configuration.apply_env_overrides()?;

        configuration.config_file = resolved_config_file.as_ref().map(|(p, _)| p.clone());
        configuration.config_file_is_explicit = config_file_is_explicit;
        configuration.config_layers = layers.into_iter().collect();

        if allow_unsupported_php_version && !configuration.allow_unsupported_php_version {
            tracing::warn!("Allowing unsupported PHP versions.");

            configuration.allow_unsupported_php_version = true;
        }

        if no_version_check && !configuration.no_version_check {
            tracing::info!("Silencing project version drift warning.");

            configuration.no_version_check = true;
        }

        if let Some(php_version) = php_version {
            tracing::info!("Overriding PHP version with {}.", php_version);

            configuration.php_version = php_version;
        }

        if let Some(threads) = threads {
            tracing::info!("Overriding thread count with {}.", threads);

            configuration.threads = threads;
        }

        if let Some(workspace) = workspace {
            tracing::info!("Overriding workspace directory with {}.", workspace.display());

            configuration.source.workspace = workspace;
        }

        if configuration.editor_url.is_none() {
            configuration.editor_url = detect_editor_url();
        }

        configuration.normalize()?;

        Ok(configuration)
    }

    /// Searches for configuration files in a project directory, falling back to global config locations.
    ///
    /// It first searches the given `root_dir` (typically the workspace/project directory)
    /// for `mago.*`, then `mago.dist.*`. If any configuration file is found there, it is
    /// returned immediately and no fallback locations are checked.
    ///
    /// If no config files are found in `root_dir`, the function searches each directory in
    /// `fallback_roots` in order for `mago.*` only.
    ///
    /// # Arguments
    ///
    /// * `root_dir` - The primary directory to search (project root)
    /// * `fallback_roots` - A list of additional directories to search if `root_dir` contains no matches
    ///
    /// # Returns
    ///
    /// A `(PathBuf, ConfigFormat)` pair, where:
    /// * The path is the resolved config file
    /// * The format indicates which file format identified it
    ///
    /// # Behavior Summary
    ///
    /// 1. Try to resolve `<root_dir>/mago.<ext>`, then `<root_dir>/mago.dist.<ext>`
    /// 2. Stop and return immediately if any matches are found
    /// 3. Otherwise, search each directory in `fallback_roots` for `mago.<ext>` in order
    /// 4. The first match wins
    ///
    /// This prevents global configuration files from overriding project-local configuration.
    fn find_config_files(root_dir: &Path, fallback_roots: &[Option<PathBuf>]) -> Option<(PathBuf, ConfigFormat)> {
        if let Some(found) = Self::find_project_config_file(root_dir) {
            return Some(found);
        }

        for root in fallback_roots.iter().flatten() {
            for format in ConfigFormat::ALL.iter() {
                for ext in format.extensions() {
                    let candidate = root.join(format!("{CONFIGURATION_FILE_NAME}.{ext}"));
                    if candidate.exists() {
                        return Some((candidate, *format));
                    }
                }
            }
        }

        None
    }

    /// The project's own `mago.<ext>`, or else its `mago.dist.<ext>`, in `root_dir`.
    pub(crate) fn find_project_config_file(root_dir: &Path) -> Option<(PathBuf, ConfigFormat)> {
        Self::project_config_candidates(root_dir).find(|(candidate, _)| candidate.exists())
    }

    /// Every path [`find_project_config_file`](Self::find_project_config_file) checks, in order.
    pub(crate) fn project_config_candidates(root_dir: &Path) -> impl Iterator<Item = (PathBuf, ConfigFormat)> + '_ {
        [CONFIGURATION_FILE_NAME, CONFIGURATION_DIST_FILE_NAME].into_iter().flat_map(move |name| {
            ConfigFormat::ALL.iter().flat_map(move |format| {
                format.extensions().iter().map(move |ext| (root_dir.join(format!("{name}.{ext}")), *format))
            })
        })
    }

    /// Apply environment-variable overrides for the small set of documented top-level
    /// scalar fields. We do **not** auto-map nested keys — anyone who needs to override
    /// nested settings does so via the config file. The supported variables are:
    ///
    /// - `MAGO_PHP_VERSION` — overrides `php-version`
    /// - `MAGO_THREADS` — overrides `threads`
    /// - `MAGO_STACK_SIZE` — overrides `stack-size`
    /// - `MAGO_ALLOW_UNSUPPORTED_PHP_VERSION` — overrides `allow-unsupported-php-version`
    /// - `MAGO_NO_VERSION_CHECK` — overrides `no-version-check`
    /// - `MAGO_EDITOR_URL` — overrides `editor-url`
    fn apply_env_overrides(&mut self) -> Result<(), Error> {
        // Env-var names are static — no per-call allocation.
        if let Ok(v) = std::env::var(ENV_PHP_VERSION) {
            self.php_version =
                v.parse().map_err(|e| Error::EnvVarParse { name: ENV_PHP_VERSION, source: Box::new(e) })?;
        }
        if let Ok(v) = std::env::var(ENV_THREADS) {
            self.threads = v.parse().map_err(|e| Error::EnvVarParse { name: ENV_THREADS, source: Box::new(e) })?;
        }
        if let Ok(v) = std::env::var(ENV_STACK_SIZE) {
            self.stack_size =
                v.parse().map_err(|e| Error::EnvVarParse { name: ENV_STACK_SIZE, source: Box::new(e) })?;
        }
        if let Ok(v) = std::env::var(ENV_ALLOW_UNSUPPORTED_PHP_VERSION) {
            self.allow_unsupported_php_version = parse_bool(&v)
                .map_err(|e| Error::EnvVarParse { name: ENV_ALLOW_UNSUPPORTED_PHP_VERSION, source: Box::new(e) })?;
        }
        if let Ok(v) = std::env::var(ENV_NO_VERSION_CHECK) {
            self.no_version_check =
                parse_bool(&v).map_err(|e| Error::EnvVarParse { name: ENV_NO_VERSION_CHECK, source: Box::new(e) })?;
        }
        if let Ok(v) = std::env::var(ENV_EDITOR_URL) {
            self.editor_url = Some(v);
        }
        Ok(())
    }

    /// Creates a default configuration anchored to a specific workspace directory.
    ///
    /// This constructor initializes a configuration with sensible defaults suitable
    /// for immediate use. All service-specific configurations (linter, formatter,
    /// analyzer, guard) use their default settings.
    ///
    /// # Default Values
    ///
    /// - **threads**: Number of logical CPUs available on the system
    /// - **stack_size**: `DEFAULT_STACK_SIZE` (typically 8MB)
    /// - **php_version**: `DEFAULT_PHP_VERSION` (latest stable PHP version)
    /// - **allow_unsupported_php_version**: `false`
    /// - **source**: Workspace-specific source configuration
    /// - **linter**: Default linter configuration
    /// - **formatter**: Default formatter configuration
    /// - **analyzer**: Default analyzer configuration
    /// - **guard**: Default guard configuration
    ///
    /// This method is primarily used as the starting point for configuration loading,
    /// with values subsequently overridden by config files and environment variables.
    ///
    /// # Arguments
    ///
    /// * `workspace` - The root directory of the workspace to analyze. This directory
    ///   serves as the base path for relative source paths and is where the database
    ///   will look for PHP files.
    ///
    /// # Returns
    ///
    /// A new `Configuration` instance with default values and the specified workspace.
    pub fn from_workspace(workspace: PathBuf) -> Self {
        Self {
            _schema: None,
            _extends: None,
            version: None,
            threads: *LOGICAL_CPUS,
            stack_size: DEFAULT_STACK_SIZE,
            php_version: DEFAULT_PHP_VERSION,
            allow_unsupported_php_version: false,
            no_version_check: false,
            version_drift_fail_level: VersionDriftFailLevel::Major,
            source: SourceConfiguration::from_workspace(workspace),
            extension_hosts: BTreeMap::new(),
            language_server: LanguageServerConfiguration::default(),
            linter: LinterConfiguration::default(),
            parser: ParserConfiguration::default(),
            formatter: FormatterConfiguration::default(),
            twig: None,
            analyzer: AnalyzerConfiguration::default(),
            guard: GuardConfiguration::default(),
            editor_url: None,
            config_file: None,
            config_file_is_explicit: false,
            config_layers: Vec::new(),
        }
    }
}

impl Configuration {
    /// Returns a filtered version of the configuration suitable for display.
    ///
    /// This method excludes linter rules that don't match the configured integrations,
    /// so that only applicable rules are shown in the output.
    #[must_use]
    pub fn to_filtered_value(&self) -> Value {
        let mut value = serde_json::json!({
            "version": self.version,
            "threads": self.threads,
            "stack-size": self.stack_size,
            "php-version": self.php_version,
            "allow-unsupported-php-version": self.allow_unsupported_php_version,
            "no-version-check": self.no_version_check,
            "version-drift-fail-level": self.version_drift_fail_level,
            "source": self.source,
            "extension-hosts": self.extension_hosts,
            "language-server": self.language_server,
            "linter": self.linter.to_filtered_value(self.php_version),
            "parser": self.parser,
            "formatter": self.formatter.to_value(),
            "analyzer": self.analyzer,
            "guard": self.guard,
        });

        if let Some(twig) = &self.twig {
            value["twig"] = serde_json::json!(twig);
        }

        value
    }

    /// Normalizes and validates configuration values.
    ///
    /// This method ensures that all configuration values are within acceptable ranges
    /// and makes sensible adjustments where needed. It is called automatically by
    /// [`load`](Self::load) after merging all configuration sources.
    ///
    /// # Normalization Rules
    ///
    /// ## Thread Count
    ///
    /// - If set to `0`: Defaults to the number of logical CPUs
    /// - Otherwise: Uses the configured value as-is
    ///
    /// ## Stack Size
    ///
    /// - If set to `0`: Uses `MAXIMUM_STACK_SIZE`
    /// - If greater than `MAXIMUM_STACK_SIZE`: Clamped to `MAXIMUM_STACK_SIZE`
    /// - If less than `MINIMUM_STACK_SIZE`: Clamped to `MINIMUM_STACK_SIZE`
    /// - Otherwise: Uses the configured value as-is
    ///
    /// ## Source Configuration
    ///
    /// Delegates to [`SourceConfiguration::normalize`] to validate workspace paths
    /// and resolve relative paths.
    ///
    /// # Returns
    ///
    /// - `Ok(())` if normalization succeeded
    /// - `Err(Error)` if source normalization failed (e.g., invalid workspace path)
    ///
    /// # Side Effects
    ///
    /// This method logs warnings and informational messages when values are adjusted,
    /// helping users understand how their configuration was interpreted.
    fn normalize(&mut self) -> Result<(), Error> {
        match self.threads {
            0 => {
                tracing::info!("Thread configuration is zero, using the number of logical CPUs: {}.", *LOGICAL_CPUS);

                self.threads = *LOGICAL_CPUS;
            }
            _ => {
                tracing::debug!("Configuration specifies {} threads.", self.threads);
            }
        }

        match self.stack_size {
            0 => {
                tracing::info!(
                    "Stack size configuration is zero, using the maximum size of {} bytes.",
                    MAXIMUM_STACK_SIZE
                );

                self.stack_size = MAXIMUM_STACK_SIZE;
            }
            s if s > MAXIMUM_STACK_SIZE => {
                tracing::warn!(
                    "Stack size configuration is too large, reducing to maximum size of {} bytes.",
                    MAXIMUM_STACK_SIZE
                );

                self.stack_size = MAXIMUM_STACK_SIZE;
            }
            s if s < MINIMUM_STACK_SIZE => {
                tracing::warn!(
                    "Stack size configuration is too small, increasing to minimum size of {} bytes.",
                    MINIMUM_STACK_SIZE
                );

                self.stack_size = MINIMUM_STACK_SIZE;
            }
            _ => {
                tracing::debug!("Configuration specifies a stack size of {} bytes.", self.stack_size);
            }
        }

        self.source.normalize()?;

        let extension_host_base = self.config_file.as_deref().and_then(Path::parent).map_or_else(
            || self.source.workspace.clone(),
            |directory| {
                if directory.is_relative() { CURRENT_DIR.join(directory) } else { directory.to_path_buf() }
            },
        );
        for (name, host) in &mut self.extension_hosts {
            host.normalize(name, &extension_host_base).map_err(Error::InvalidExtensionHostConfiguration)?;
        }

        if let Some(b) = self.analyzer.baseline.take() {
            let resolved = if b.is_relative() { self.source.workspace.join(&b) } else { b };
            tracing::debug!("Analyzer baseline configuration from {}.", resolved.display());
            self.analyzer.baseline = Some(resolved);
        }

        if let Some(b) = self.linter.baseline.take() {
            let resolved = if b.is_relative() { self.source.workspace.join(&b) } else { b };
            tracing::debug!("Linter baseline configuration from {}.", resolved.display());
            self.linter.baseline = Some(resolved);
        }

        if let Some(linter) = self.twig.as_mut().and_then(|twig| twig.linter.as_mut())
            && let Some(baseline) = linter.baseline.take()
        {
            linter.baseline =
                Some(if baseline.is_relative() { self.source.workspace.join(baseline) } else { baseline });
        }

        if let Some(b) = self.guard.baseline.take() {
            let resolved = if b.is_relative() { self.source.workspace.join(&b) } else { b };
            tracing::debug!("Guard baseline configuration from {}.", resolved.display());
            self.guard.baseline = Some(resolved);
        }

        Ok(())
    }
}

#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use core::str;
    use std::fs;

    use mago_linter::settings::ExternalRuleSettings;
    use mago_linter::settings::RulesSettings;
    use mago_reporting::Level;
    use pretty_assertions::assert_eq;
    use tempfile::env::temp_dir;

    use super::*;

    fn load_config(workspace_path: Option<PathBuf>) -> Configuration {
        temp_env::with_vars(
            [
                ("HOME", temp_dir().to_str()),
                ("MAGO_THREADS", None),
                ("MAGO_PHP_VERSION", None),
                ("MAGO_ALLOW_UNSUPPORTED_PHP_VERSION", None),
            ],
            || Configuration::load(workspace_path, None, None, None, false, false).unwrap(),
        )
    }

    #[test]
    fn test_take_defaults() {
        let workspace_path = temp_dir().join("workspace-0");
        std::fs::create_dir_all(&workspace_path).unwrap();

        let config = load_config(Some(workspace_path));

        assert_eq!(config.threads, *LOGICAL_CPUS)
    }

    #[test]
    fn extension_hosts_resolve_from_the_configuration_directory() {
        let directory = temp_dir().join("extension-configuration");
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let configuration_file = directory.join("mago.toml");
        write_file(
            &configuration_file,
            r#"
[extension-hosts.php]
command = ["./vendor/bin/mago-extension", "--verbose"]
workers = 2
working-directory = "project"
request-timeout-ms = 1234
environment = { APP_ENV = "test" }
"#,
        );

        let configuration = load_isolated(&configuration_file);
        let host = &configuration.extension_hosts["php"];
        let command = host.worker_command(None).unwrap();

        assert_eq!(command.program(), directory.join("./vendor/bin/mago-extension"));
        assert_eq!(command.arguments(), ["--verbose"]);
        assert_eq!(command.current_directory(), Some(directory.join("project").as_path()));
        assert_eq!(host.worker_count(configuration.threads).get(), 2);
        assert_eq!(host.worker_pool_options().request_timeout, std::time::Duration::from_millis(1234));
    }

    #[test]
    fn issue_3252() {
        let directory = temp_dir().join("extension-cache-directory");
        let _ = fs::remove_dir_all(&directory);
        let cache = directory.join("cache");
        let cache_directories = |project: &str| {
            let file = directory.join(project).join("mago.toml");
            write_file(
                &file,
                "[extension-hosts]\nfirst = { command = [\"php\"] }\nsecond = { command = [\"php\"] }\nthird = { command = [\"php\"], environment = { MAGO_EXTENSION_CACHE_DIR = \"custom\" } }\n",
            );

            temp_env::with_vars([("XDG_CACHE_HOME", Some(&cache))], || {
                let hosts = Configuration::load(None, Some(&file), None, None, false, false).unwrap().extension_hosts;
                assert!(hosts["third"].cache_directory().is_none());
                ["first", "second"].map(|host| hosts[host].cache_directory().unwrap().to_path_buf())
            })
        };

        let first_project = cache_directories("one");
        let second_project = cache_directories("two");

        assert_eq!(first_project, cache_directories("one"));
        assert!(first_project.iter().all(|path| path.starts_with(cache.join("mago/extensions"))));
        assert_ne!(first_project[0], first_project[1]);
        assert_ne!(first_project[0], second_project[0]);
        assert!(!cache.exists());
    }

    #[test]
    fn issue_3267() {
        let directory = temp_dir().join("extension-unusable-cache-directory");
        let _ = fs::remove_dir_all(&directory);
        let file = directory.join("mago.toml");
        write_file(&file, "[extension-hosts]\nhost = { command = [\"php\"] }\n");

        let is_usable = |cache: &Path| {
            temp_env::with_vars([("XDG_CACHE_HOME", Some(cache))], || {
                let hosts = Configuration::load(None, Some(&file), None, None, false, false).unwrap().extension_hosts;
                crate::extensions::usable_cache_directory("host", &hosts["host"]).is_some_and(Path::is_dir)
            })
        };

        assert!(is_usable(&directory.join("cache")));
        assert!(!is_usable(&file));
    }

    #[test]
    fn extension_hosts_are_adaptive_when_worker_count_is_omitted() {
        let directory = temp_dir().join("adaptive-extension-configuration");
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let configuration_file = directory.join("mago.toml");
        write_file(&configuration_file, "[extension-hosts.php]\ncommand = [\"php\", \"worker.php\"]\n");

        let configuration = load_isolated(&configuration_file);
        let host = &configuration.extension_hosts["php"];

        assert_eq!(host.workers, 0);
        assert_eq!(host.worker_count(configuration.threads).get(), configuration.threads);
    }

    #[test]
    fn enabled_extension_host_requires_a_command() {
        let directory = temp_dir().join("extension-missing-command");
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let configuration_file = directory.join("mago.toml");
        write_file(&configuration_file, "[extension-hosts.php]\n");

        let error = Configuration::load(None, Some(&configuration_file), None, None, false, false)
            .expect_err("enabled extension without a command should fail");

        assert!(matches!(error, Error::InvalidExtensionHostConfiguration(_)));
        assert!(error.to_string().contains("extension host `php` must define a non-empty command"));
    }

    #[test]
    fn disabled_extension_host_may_omit_its_command() {
        let directory = temp_dir().join("disabled-extension");
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let configuration_file = directory.join("mago.toml");
        write_file(&configuration_file, "[extension-hosts.php]\nenabled = false\n");

        let configuration = load_isolated(&configuration_file);

        assert!(!configuration.extension_hosts["php"].enabled);
    }

    #[test]
    fn extension_hosts_can_be_overridden_by_name_through_extends() {
        let directory = temp_dir().join("extended-extension-configuration");
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        write_file(
            &directory.join("base.toml"),
            "[extension-hosts.php]\ncommand = [\"php\", \"worker.php\"]\nworkers = 2\n",
        );
        write_file(&directory.join("mago.toml"), "extends = \"base.toml\"\n[extension-hosts.php]\nenabled = false\n");

        let configuration = load_isolated(&directory.join("mago.toml"));
        let host = &configuration.extension_hosts["php"];

        assert!(!host.enabled);
        assert_eq!(host.command, ["php", "worker.php"]);
        assert_eq!(host.workers, 2);
    }

    #[test]
    fn extension_rules_are_configured_by_their_codes() {
        let directory = temp_dir().join("extension-rule-configuration");
        let _ = fs::remove_dir_all(&directory);
        let configuration_file = directory.join("mago.toml");
        write_file(
            &configuration_file,
            r#"
[linter.rules]
no-eval = { exclude = ["tests/"] }
"acme/no-eval" = { enabled = false, level = "warning", exclude = ["tests/"] }

[linter.rules."acme/no-exit"]
level = "error"
"#,
        );

        let configuration = load_isolated(&configuration_file);
        let rules = &configuration.linter.rules;

        assert_eq!(rules.no_eval.exclude, ["tests/"]);
        assert_eq!(
            rules.extensions["acme/no-eval"],
            ExternalRuleSettings {
                enabled: Some(false),
                level: Some(Level::Warning),
                exclude: vec!["tests/".to_string()]
            }
        );
        assert_eq!(
            rules.extensions["acme/no-exit"],
            ExternalRuleSettings { level: Some(Level::Error), ..ExternalRuleSettings::default() }
        );

        let serialized = serde_json::to_value(rules).unwrap();
        assert_eq!(serialized["no-eval"]["exclude"], serde_json::json!(["tests/"]));
        assert_eq!(
            serialized["acme/no-eval"],
            serde_json::json!({ "enabled": false, "level": "Warning", "exclude": ["tests/"] })
        );
        assert_eq!(serde_json::from_value::<RulesSettings>(serialized).unwrap().extensions, rules.extensions);
    }

    #[test]
    fn unknown_built_in_rule_codes_are_rejected() {
        let directory = temp_dir().join("unknown-built-in-rule");
        let _ = fs::remove_dir_all(&directory);
        let configuration_file = directory.join("mago.toml");
        write_file(&configuration_file, "[linter.rules]\nno-evl = { enabled = false }\n");

        let error = Configuration::load(None, Some(&configuration_file), None, None, false, false)
            .expect_err("a misspelled built-in rule should fail");

        assert!(error.to_string().contains("unknown field `no-evl`"));
    }

    #[test]
    fn invalid_extension_rule_settings_are_rejected() {
        let directory = temp_dir().join("invalid-extension-rule");
        let _ = fs::remove_dir_all(&directory);
        let configuration_file = directory.join("mago.toml");
        write_file(&configuration_file, "[linter.rules]\n\"acme/no-eval\" = { threshold = 3 }\n");

        let error = Configuration::load(None, Some(&configuration_file), None, None, false, false)
            .expect_err("an unknown extension rule option should fail");

        assert!(error.to_string().contains("invalid settings for rule `acme/no-eval`: unknown field `threshold`"));
    }

    #[test]
    fn test_toml_has_precedence_when_multiple_configs_present() {
        let workspace_path = temp_dir().join("workspace-with-multiple-configs");
        let _ = std::fs::remove_dir_all(&workspace_path);
        std::fs::create_dir_all(&workspace_path).unwrap();

        create_tmp_file("threads = 3", &workspace_path, "toml");
        create_tmp_file("threads: 2\nphp-version: \"7.4.0\"", &workspace_path, "yaml");
        create_tmp_file("{\"threads\": 1,\"php-version\":\"8.1.0\"}", &workspace_path, "json");

        let config = load_config(Some(workspace_path));

        assert_eq!(config.threads, 3);
        assert_eq!(config.php_version.to_string(), DEFAULT_PHP_VERSION.to_string())
    }

    #[test]
    fn test_dist_config_is_loaded_when_primary_config_is_absent() {
        let workspace_path = temp_dir().join("workspace-with-dist-config");
        let _ = std::fs::remove_dir_all(&workspace_path);
        std::fs::create_dir_all(&workspace_path).unwrap();

        create_named_tmp_file("threads = 3", &workspace_path, CONFIGURATION_DIST_FILE_NAME, "toml");

        let config = load_config(Some(workspace_path.clone()));

        assert_eq!(config.threads, 3);
        assert_eq!(config.config_file, Some(workspace_path.join("mago.dist.toml")));
    }

    #[test]
    fn test_primary_config_has_precedence_over_dist_config() {
        let workspace_path = temp_dir().join("workspace-with-primary-and-dist-config");
        let _ = std::fs::remove_dir_all(&workspace_path);
        std::fs::create_dir_all(&workspace_path).unwrap();

        create_tmp_file("threads = 5", &workspace_path, "toml");
        create_named_tmp_file("threads = 3", &workspace_path, CONFIGURATION_DIST_FILE_NAME, "toml");

        let config = load_config(Some(workspace_path.clone()));

        assert_eq!(config.threads, 5);
        assert_eq!(config.config_file, Some(workspace_path.join("mago.toml")));
    }

    #[test]
    fn test_global_dist_config_is_not_loaded() {
        let workspace_path = temp_dir().join("workspace-without-config");
        let xdg_config_home_path = temp_dir().join("xdg-config-home-with-dist-config");
        let _ = std::fs::remove_dir_all(&workspace_path);
        let _ = std::fs::remove_dir_all(&xdg_config_home_path);
        std::fs::create_dir_all(&workspace_path).unwrap();
        std::fs::create_dir_all(&xdg_config_home_path).unwrap();

        create_named_tmp_file("threads = 3", &xdg_config_home_path, CONFIGURATION_DIST_FILE_NAME, "toml");

        let config = load_config(Some(workspace_path));

        assert_eq!(config.config_file, None);
        assert_eq!(config.threads, *LOGICAL_CPUS);
    }

    #[test]
    fn test_env_config_override_all_others() {
        let workspace_path = temp_dir().join("workspace-1");
        let config_path = temp_dir().join("config-1");

        std::fs::create_dir_all(&workspace_path).unwrap();
        std::fs::create_dir_all(&config_path).unwrap();

        let config_file_path = create_tmp_file("threads = 1", &config_path, "toml");
        create_tmp_file("threads = 2", &workspace_path, "toml");

        let config = temp_env::with_vars(
            [
                ("HOME", None),
                ("MAGO_THREADS", Some("3")),
                ("MAGO_PHP_VERSION", None),
                ("MAGO_ALLOW_UNSUPPORTED_PHP_VERSION", None),
            ],
            || Configuration::load(Some(workspace_path), Some(&config_file_path), None, None, false, false).unwrap(),
        );

        assert_eq!(config.threads, 3);
    }

    #[test]
    fn test_config_cancel_workspace() {
        let workspace_path = temp_dir().join("workspace-2");
        let config_path = temp_dir().join("config-2");

        std::fs::create_dir_all(&workspace_path).unwrap();
        std::fs::create_dir_all(&config_path).unwrap();

        create_tmp_file("threads = 2\nphp-version = \"7.4.0\"", &workspace_path, "toml");

        let config_file_path = create_tmp_file("threads = 1", &config_path, "toml");
        let config = temp_env::with_vars(
            [
                ("HOME", None::<&str>),
                ("MAGO_THREADS", None),
                ("MAGO_PHP_VERSION", None),
                ("MAGO_ALLOW_UNSUPPORTED_PHP_VERSION", None),
            ],
            || Configuration::load(Some(workspace_path), Some(&config_file_path), None, None, false, false).unwrap(),
        );

        assert_eq!(config.threads, 1);
        assert_eq!(config.php_version.to_string(), DEFAULT_PHP_VERSION.to_string());
    }

    #[test]
    fn test_workspace_has_precedence_over_global() {
        let home_path = temp_dir().join("home-3");
        let xdg_config_home_path = temp_dir().join("xdg-config-home-3");
        let workspace_path = temp_dir().join("workspace-3");

        let _ = std::fs::remove_dir_all(&home_path);
        let _ = std::fs::remove_dir_all(&xdg_config_home_path);
        let _ = std::fs::remove_dir_all(&workspace_path);

        std::fs::create_dir_all(&home_path).unwrap();
        std::fs::create_dir_all(&xdg_config_home_path).unwrap();
        std::fs::create_dir_all(&workspace_path).unwrap();

        create_tmp_file("threads: 2\nphp-version: \"8.1.0\"", &workspace_path.to_owned(), "yaml");
        create_tmp_file("threads = 3\nphp-version = \"7.4.0\"", &home_path, "toml");
        create_tmp_file("source.excludes = [\"yes\"]", &xdg_config_home_path, "toml");

        let config = temp_env::with_vars(
            [
                ("HOME", Some(home_path)),
                ("XDG_CONFIG_HOME", Some(xdg_config_home_path)),
                ("MAGO_THREADS", None),
                ("MAGO_PHP_VERSION", None),
                ("MAGO_ALLOW_UNSUPPORTED_PHP_VERSION", None),
            ],
            || Configuration::load(Some(workspace_path.clone()), None, None, None, false, false).unwrap(),
        );

        assert_eq!(config.threads, 2);
        assert_eq!(config.php_version.to_string(), "8.1.0".to_string());
        assert_eq!(config.source.excludes, Vec::<String>::new());
    }

    fn create_tmp_file(config_content: &str, folder: &PathBuf, extension: &str) -> PathBuf {
        create_named_tmp_file(config_content, folder, CONFIGURATION_FILE_NAME, extension)
    }

    fn create_named_tmp_file(config_content: &str, folder: &PathBuf, name: &str, extension: &str) -> PathBuf {
        fs::create_dir_all(folder).unwrap();
        let config_path = folder.join(format!("{name}.{extension}"));
        fs::write(&config_path, config_content).unwrap();
        config_path
    }

    fn write_file(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn load_isolated(file: &Path) -> Configuration {
        try_load_isolated(file).unwrap()
    }

    /// Load `file` without the global configuration and without the environment variables
    /// read during loading.
    fn try_load_isolated(file: &Path) -> Result<Configuration, Error> {
        temp_env::with_vars(
            [
                ("HOME", None::<&str>),
                ("XDG_CONFIG_HOME", None),
                ("MAGO_THREADS", None),
                ("MAGO_PHP_VERSION", None),
                ("MAGO_ALLOW_UNSUPPORTED_PHP_VERSION", None),
                ("COMPOSER_VENDOR_DIR", None),
            ],
            || Configuration::load(None, Some(file), None, None, false, false),
        )
    }

    #[test]
    fn test_extends_single_string() {
        let dir = temp_dir().join("extends-single");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("base.toml"), "threads = 7\nphp-version = \"8.0.0\"\n");
        write_file(&dir.join("mago.toml"), "extends = \"base.toml\"\nphp-version = \"8.3.0\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 7);
        assert_eq!(config.php_version.to_string(), "8.3.0");
    }

    #[test]
    fn test_extends_array_in_order() {
        let dir = temp_dir().join("extends-array");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("a.toml"), "threads = 1\nphp-version = \"8.0.0\"\n");
        write_file(&dir.join("b.toml"), "threads = 2\n");
        write_file(&dir.join("mago.toml"), "extends = [\"a.toml\", \"b.toml\"]\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 2);
        assert_eq!(config.php_version.to_string(), "8.0.0");
    }

    #[test]
    fn test_extends_relative_to_config_file_not_cwd() {
        let dir = temp_dir().join("extends-relative");
        let _ = fs::remove_dir_all(&dir);
        let nested = dir.join("nested");
        fs::create_dir_all(&nested).unwrap();

        write_file(&nested.join("base.toml"), "threads = 9\n");
        write_file(&nested.join("mago.toml"), "extends = \"base.toml\"\n");

        let config = load_isolated(&nested.join("mago.toml"));
        assert_eq!(config.threads, 9);
    }

    #[test]
    fn test_extends_directory_picks_up_mago_file() {
        let dir = temp_dir().join("extends-dir");
        let _ = fs::remove_dir_all(&dir);
        let configs = dir.join("configs");
        fs::create_dir_all(&configs).unwrap();

        write_file(&configs.join("mago.toml"), "threads = 5\n");
        write_file(&dir.join("mago.toml"), "extends = \"configs\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 5);
    }

    #[test]
    fn test_extends_directory_without_config_warns_and_skips() {
        let dir = temp_dir().join("extends-empty-dir");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("empty")).unwrap();
        write_file(&dir.join("mago.toml"), "extends = \"empty\"\nthreads = 3\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 3);
    }

    #[test]
    fn test_extends_array_excludes_concat() {
        let dir = temp_dir().join("extends-array-concat");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("base.toml"), "[source]\nexcludes = [\"vendor\", \"node_modules\"]\n");
        write_file(&dir.join("mago.toml"), "extends = \"base.toml\"\n[source]\nexcludes = [\"build\"]\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.source.excludes, vec!["vendor", "node_modules", "build"]);
    }

    #[test]
    fn test_extends_replaces_an_extension_host_command() {
        let dir = temp_dir().join("extends-host-command");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("base.toml"), "[extension-hosts.acme]\ncommand = [\"php\", \"vendor/acme/worker.php\"]\n");
        write_file(
            &dir.join("mago.toml"),
            "extends = \"base.toml\"\n[extension-hosts.acme]\ncommand = [\"php\", \".mago/worker.php\"]\n",
        );

        let config = load_isolated(&dir.join("mago.toml"));

        // Concatenating would give ["php", "vendor/acme/worker.php", "php", ".mago/worker.php"],
        // which silently starts the base layer's worker and drops the project's own.
        assert_eq!(config.extension_hosts["acme"].command, vec!["php", ".mago/worker.php"]);
    }

    #[test]
    fn test_extends_keeps_an_extension_host_command_it_does_not_redeclare() {
        let dir = temp_dir().join("extends-host-command-inherited");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("base.toml"), "[extension-hosts.acme]\ncommand = [\"php\", \"vendor/acme/worker.php\"]\n");
        write_file(&dir.join("mago.toml"), "extends = \"base.toml\"\n[extension-hosts.acme]\nworkers = 3\n");

        let config = load_isolated(&dir.join("mago.toml"));
        let host = &config.extension_hosts["acme"];

        assert_eq!(host.command, vec!["php", "vendor/acme/worker.php"]);
        assert_eq!(host.workers, 3);
    }

    /// Write a Composer 2 `vendor/composer/installed.json` under `project`, with `packages`
    /// given as `(name, install-path)` pairs.
    fn write_installed_packages(project: &Path, packages: &[(&str, &str)]) {
        let packages = packages
            .iter()
            .map(|(name, install_path)| serde_json::json!({ "name": name, "install-path": install_path }))
            .collect::<Vec<_>>();

        write_file(
            &project.join("vendor/composer/installed.json"),
            &serde_json::json!({ "packages": packages, "dev": true }).to_string(),
        );
    }

    #[test]
    fn test_extends_composer_package_as_directory() {
        let dir = temp_dir().join("extends-package-directory");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/mago-config", "../acme/mago-config")]);
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("mago.toml"), "extends = \"composer:acme/mago-config\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 7);
    }

    #[test]
    fn test_extends_composer_package_file() {
        let dir = temp_dir().join("extends-package-file");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/mago-config", "../acme/mago-config")]);
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("vendor/acme/mago-config/presets/strict.mago.toml"), "threads = 5\n");
        write_file(&dir.join("mago.toml"), "extends = \"composer:acme/mago-config/presets/strict.mago.toml\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 5);
    }

    #[test]
    fn test_extends_composer_package_is_found_from_a_nested_directory() {
        let dir = temp_dir().join("extends-package-nested");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/mago-config", "../acme/mago-config")]);
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("web/modules/contrib/foo/mago.toml"), "extends = \"composer:acme/mago-config\"\n");

        let config = load_isolated(&dir.join("web/modules/contrib/foo/mago.toml"));
        assert_eq!(config.threads, 7);
    }

    #[test]
    fn test_extends_composer_package_installed_outside_vendor() {
        let dir = temp_dir().join("extends-package-install-path");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/mago-config", "../../web/modules/contrib/mago_config")]);
        write_file(&dir.join("web/modules/contrib/mago_config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("web/modules/custom/foo/mago.toml"), "extends = \"composer:acme/mago-config\"\n");

        let config = load_isolated(&dir.join("web/modules/custom/foo/mago.toml"));
        assert_eq!(config.threads, 7);
    }

    #[test]
    fn test_extends_composer_package_skips_a_vendor_directory_that_does_not_list_it() {
        let dir = temp_dir().join("extends-package-two-vendors");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/mago-config", "../acme/mago-config")]);
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_installed_packages(&dir.join("modules/foo"), &[("acme/other", "../acme/other")]);
        write_file(&dir.join("modules/foo/mago.toml"), "extends = \"composer:acme/mago-config\"\n");

        let config = load_isolated(&dir.join("modules/foo/mago.toml"));
        assert_eq!(config.threads, 7);
    }

    #[test]
    fn test_extends_composer_package_without_install_path_uses_vendor() {
        let dir = temp_dir().join("extends-package-composer-1");
        let _ = fs::remove_dir_all(&dir);

        write_file(&dir.join("vendor/composer/installed.json"), "[{\"name\": \"acme/mago-config\"}]");
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("mago.toml"), "extends = \"composer:acme/mago-config\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 7);
    }

    #[test]
    fn test_extends_missing_composer_package_is_an_error() {
        let dir = temp_dir().join("extends-package-missing");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/other", "../acme/other")]);
        write_file(&dir.join("modules/foo/mago.toml"), "extends = \"composer:acme/mago-config\"\n");

        let error = try_load_isolated(&dir.join("modules/foo/mago.toml")).unwrap_err();
        let Error::ExtendsPackageNotFound { package, searched, .. } = &error else {
            panic!("expected `ExtendsPackageNotFound`, got {error:?}");
        };

        assert_eq!(package, "acme/mago-config");
        assert_eq!(searched, &vec![dir.join("vendor/composer/installed.json")]);

        let message = error.to_string();
        assert!(message.contains("the Composer package `acme/mago-config` is not installed"), "{message}");
        assert!(message.contains("installed.json"), "{message}");
    }

    #[test]
    fn test_extends_missing_file_in_a_composer_package_is_an_error() {
        let dir = temp_dir().join("extends-package-missing-file");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/mago-config", "../acme/mago-config")]);
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("mago.toml"), "extends = \"composer:acme/mago-config/strict.toml\"\n");

        let error = try_load_isolated(&dir.join("mago.toml")).unwrap_err();
        let Error::ExtendsTargetNotFound { resolved, .. } = &error else {
            panic!("expected `ExtendsTargetNotFound`, got {error:?}");
        };

        assert_eq!(resolved, &dir.join("vendor/acme/mago-config/strict.toml"));
    }

    #[test]
    fn test_extends_entry_without_the_prefix_is_a_path() {
        let dir = temp_dir().join("extends-package-no-prefix");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/mago-config", "../acme/mago-config")]);
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("mago.toml"), "extends = \"acme/mago-config\"\n");

        let error = try_load_isolated(&dir.join("mago.toml")).unwrap_err();
        let Error::ExtendsTargetNotFound { resolved, .. } = &error else {
            panic!("expected `ExtendsTargetNotFound`, got {error:?}");
        };

        assert_eq!(resolved, &dir.join("acme/mago-config"));
    }

    #[test]
    fn test_extends_composer_entry_that_does_not_name_a_package_is_an_error() {
        let dir = temp_dir().join("extends-package-invalid");
        let _ = fs::remove_dir_all(&dir);

        for entry in ["composer:acme", "composer:acme/", "composer:/acme/mago-config"] {
            write_file(&dir.join("mago.toml"), &format!("extends = \"{entry}\"\n"));

            let error = try_load_isolated(&dir.join("mago.toml")).unwrap_err();
            let Error::InvalidExtendsEntry { reason, .. } = &error else {
                panic!("expected `InvalidExtendsEntry` for `{entry}`, got {error:?}");
            };

            assert!(reason.contains(entry), "{reason}");
        }
    }

    #[test]
    fn test_extends_composer_package_in_a_configured_vendor_directory() {
        let dir = temp_dir().join("extends-package-vendor-dir");
        let _ = fs::remove_dir_all(&dir);

        write_file(&dir.join("composer.json"), "{\"config\": {\"vendor-dir\": \"libraries\"}}");
        write_file(
            &dir.join("libraries/composer/installed.json"),
            "{\"packages\": [{\"name\": \"acme/mago-config\", \"install-path\": \"../acme/mago-config\"}]}",
        );
        write_file(&dir.join("libraries/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("modules/foo/mago.toml"), "extends = \"composer:acme/mago-config\"\n");

        let config = load_isolated(&dir.join("modules/foo/mago.toml"));
        assert_eq!(config.threads, 7);
    }

    #[test]
    fn test_extends_composer_package_name_ignores_case() {
        let dir = temp_dir().join("extends-package-case");
        let _ = fs::remove_dir_all(&dir);

        write_file(&dir.join("vendor/composer/installed.json"), "[{\"name\": \"acme/mago-config\"}]");
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("mago.toml"), "extends = \"composer:Acme/Mago-Config\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 7);
    }

    #[test]
    fn test_extends_composer_metapackage_is_an_error() {
        let dir = temp_dir().join("extends-package-metapackage");
        let _ = fs::remove_dir_all(&dir);

        write_file(
            &dir.join("vendor/composer/installed.json"),
            "{\"packages\": [{\"name\": \"acme/recommended\", \"install-path\": null}]}",
        );
        write_file(&dir.join("mago.toml"), "extends = \"composer:acme/recommended\"\n");

        let error = try_load_isolated(&dir.join("mago.toml")).unwrap_err();
        let Error::InvalidExtendsEntry { reason, .. } = &error else {
            panic!("expected `InvalidExtendsEntry`, got {error:?}");
        };

        assert!(reason.contains("metapackage"), "{reason}");
    }

    #[test]
    fn test_extends_composer_package_skips_a_broken_installed_file() {
        let dir = temp_dir().join("extends-package-broken-installed");
        let _ = fs::remove_dir_all(&dir);

        write_installed_packages(&dir, &[("acme/mago-config", "../acme/mago-config")]);
        write_file(&dir.join("vendor/acme/mago-config/mago.toml"), "threads = 7\n");
        write_file(&dir.join("modules/foo/vendor/composer/installed.json"), "{\"packages\": [");
        write_file(&dir.join("modules/foo/mago.toml"), "extends = \"composer:acme/mago-config\"\n");

        let config = load_isolated(&dir.join("modules/foo/mago.toml"));
        assert_eq!(config.threads, 7);
    }

    #[test]
    fn test_extends_composer_root_package() {
        let dir = temp_dir().join("extends-package-root");
        let _ = fs::remove_dir_all(&dir);

        write_file(&dir.join("composer.json"), "{\"name\": \"acme/mago-config\"}");
        write_installed_packages(&dir, &[("acme/other", "../acme/other")]);
        write_file(&dir.join("presets/strict.mago.toml"), "threads = 5\n");
        write_file(
            &dir.join("tests/fixture/mago.toml"),
            "extends = \"composer:acme/mago-config/presets/strict.mago.toml\"\n",
        );

        let config = load_isolated(&dir.join("tests/fixture/mago.toml"));
        assert_eq!(config.threads, 5);
    }

    #[test]
    fn test_extends_expands_the_directory_of_the_declaring_layer() {
        let dir = temp_dir().join("extends-directory-placeholder");
        let _ = fs::remove_dir_all(&dir);

        let shared = dir.join("shared");

        write_file(
            &shared.join("mago.toml"),
            "[extension-hosts.acme]\ncommand = [\"php\", \"-d\", \"memory_limit=-1\", \"%dir%/resources/worker.php\"]\n",
        );
        write_file(
            &dir.join("mago.toml"),
            "extends = \"shared\"\n\
             [extension-hosts.local]\n\
             command = [\"%dir%/bin/worker\", \"--root=%dir%\"]\n\
             working-directory = \"%dir%/work\"\n\
             environment = { WORKER_HOME = \"%dir%/home\" }\n",
        );

        let config = load_isolated(&dir.join("mago.toml"));

        // Paths are compared as paths: on Windows, `%dir%` has `\` separators and the rest of
        // the value keeps its `/`.
        let acme = config.extension_hosts["acme"].worker_command().unwrap();
        assert_eq!(acme.program(), "php");
        assert_eq!(&acme.arguments()[..2], ["-d", "memory_limit=-1"]);
        assert_eq!(Path::new(&acme.arguments()[2]), shared.join("resources/worker.php"));
        // Mago still starts the worker in the project, where the code to check is.
        assert_eq!(acme.current_directory(), Some(dir.as_path()));

        let local = config.extension_hosts["local"].worker_command().unwrap();
        assert_eq!(Path::new(local.program()), dir.join("bin/worker"));
        let root = local.arguments()[0].to_str().unwrap().strip_prefix("--root=").unwrap();
        assert_eq!(Path::new(root), dir);
        assert_eq!(local.current_directory(), Some(dir.join("work").as_path()));
        assert_eq!(Path::new(&config.extension_hosts["local"].environment["WORKER_HOME"]), dir.join("home"));
    }

    #[test]
    fn test_schema_accepts_extension_rule_codes() {
        let schema = serde_json::to_value(schemars::schema_for!(Configuration)).unwrap();
        let rules = &schema["$defs"]["RulesSettings"];

        assert_eq!(rules["additionalProperties"], serde_json::json!(false));
        assert_eq!(rules["patternProperties"]["/"]["additionalProperties"], serde_json::json!(false));
        assert!(!rules["patternProperties"]["/"]["properties"]["exclude"].is_null());
    }

    #[test]
    fn test_schema_accepts_the_extends_directive() {
        let schema = serde_json::to_value(schemars::schema_for!(Configuration)).unwrap();

        // A directive missing from an `additionalProperties: false` schema is an error.
        assert_eq!(schema["additionalProperties"], serde_json::json!(false));

        let extends = &schema["properties"]["extends"];
        assert!(!extends.is_null(), "`extends` must be part of the published schema");

        let definition = &schema["$defs"]["ExtendsDirective"]["anyOf"];
        assert_eq!(definition[0]["type"], "string");
        assert_eq!(definition[1]["type"], "array");
        assert_eq!(definition[1]["items"]["type"], "string");
    }

    #[test]
    fn test_extends_cycle_is_detected() {
        let dir = temp_dir().join("extends-cycle");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("a.toml"), "extends = \"b.toml\"\n");
        write_file(&dir.join("b.toml"), "extends = \"a.toml\"\n");

        let result = Configuration::load(None, Some(&dir.join("a.toml")), None, None, false, false);
        assert!(result.is_err(), "expected cycle to be detected");
    }

    #[test]
    fn test_extends_transitive_chain() {
        let dir = temp_dir().join("extends-transitive");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("grandparent.toml"), "threads = 1\nphp-version = \"8.0.0\"\n");
        write_file(&dir.join("parent.toml"), "extends = \"grandparent.toml\"\nthreads = 2\n");
        write_file(&dir.join("mago.toml"), "extends = \"parent.toml\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 2);
        assert_eq!(config.php_version.to_string(), "8.0.0");
    }

    #[test]
    fn test_extends_mixed_formats() {
        let dir = temp_dir().join("extends-mixed");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("base.json"), "{\"threads\": 4}\n");
        write_file(&dir.join("middle.yaml"), "extends: \"base.json\"\nphp-version: \"8.2.0\"\n");
        write_file(&dir.join("mago.toml"), "extends = \"middle.yaml\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        assert_eq!(config.threads, 4);
        assert_eq!(config.php_version.to_string(), "8.2.0");
    }

    /// A 5-deep chain mixing every supported format. Each layer contributes one distinct
    /// piece of the final configuration so we can assert the whole stack merged correctly.
    ///
    /// Chain (innermost to outermost):
    ///
    ///   bottom.toml      -> stack-size = 16_777_216         (deepest base, within bounds)
    ///   layer-yml.yml    extends bottom.toml,
    ///                    threads = 7
    ///   layer-json.json  extends layer-yml.yml,
    ///                    php-version = "8.1.0"
    ///   layer-yaml.yaml  extends layer-json.json,
    ///                    allow-unsupported-php-version = true
    ///   mago.toml        extends layer-yaml.yaml,
    ///                    php-version = "8.3.0"  (overrides layer-json)
    #[test]
    fn test_extends_long_mixed_format_chain() {
        let dir = temp_dir().join("extends-long-chain");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_file(&dir.join("bottom.toml"), "stack-size = 16777216\n");
        write_file(&dir.join("layer-yml.yml"), "extends: \"bottom.toml\"\nthreads: 7\n");
        write_file(
            &dir.join("layer-json.json"),
            "{\n  \"extends\": \"layer-yml.yml\",\n  \"php-version\": \"8.1.0\"\n}\n",
        );
        write_file(&dir.join("layer-yaml.yaml"), "extends: \"layer-json.json\"\nallow-unsupported-php-version: true\n");
        write_file(&dir.join("mago.toml"), "extends = \"layer-yaml.yaml\"\nphp-version = \"8.3.0\"\n");

        let config = load_isolated(&dir.join("mago.toml"));
        // Deepest layer survives as long as no later layer overrides it.
        assert_eq!(config.stack_size, 16_777_216);
        // Set in layer-yml.yml, never overridden.
        assert_eq!(config.threads, 7);
        // Set in layer-json.json, then overridden by the outermost mago.toml.
        assert_eq!(config.php_version.to_string(), "8.3.0");
        // Set in layer-yaml.yaml.
        assert!(config.allow_unsupported_php_version);
    }

    #[test]
    fn test_supports_schema_in_config() {
        let dir = temp_dir().join("supports-schema-in-config");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let config_path = dir.join("mago.toml");

        write_file(&config_path, "\"$schema\" = \"mago_json_schema.json\"\n");

        let config = load_isolated(&config_path);

        // Really we don't care about this we just want to make sure
        // that `load_isolated` doesn't panic.
        assert!(config._schema.is_some());
    }
}

/// Auto-detect the editor URL template from environment hints.
///
/// Checks terminal environment variables to determine which editor is running,
/// and returns the appropriate URL template for clickable file paths.
fn detect_editor_url() -> Option<String> {
    if let Ok(bundle_id) = std::env::var("__CFBundleIdentifier") {
        let url = match bundle_id.as_str() {
            "com.jetbrains.PhpStorm" | "com.jetbrains.PhpStorm-EAP" => {
                "phpstorm://open?file=%file%&line=%line%&column=%column%"
            }
            "com.jetbrains.intellij" | "com.jetbrains.intellij.ce" => {
                "idea://open?file=%file%&line=%line%&column=%column%"
            }
            "com.jetbrains.WebStorm" | "com.jetbrains.WebStorm-EAP" => {
                "webstorm://open?file=%file%&line=%line%&column=%column%"
            }
            "dev.zed.Zed" | "dev.zed.Zed-Preview" => "zed://file/%file%:%line%:%column%",
            "com.microsoft.VSCode" => "vscode://file/%file%:%line%:%column%",
            "com.microsoft.VSCodeInsiders" => "vscode-insiders://file/%file%:%line%:%column%",
            "com.sublimetext.4" | "com.sublimetext.3" => "subl://open?url=file://%file%&line=%line%&column=%column%",
            _ => return None,
        };

        tracing::debug!("Auto-detected editor URL from __CFBundleIdentifier={bundle_id}");

        return Some(url.to_string());
    }

    if let Ok(term_program) = std::env::var("TERM_PROGRAM") {
        let url = match term_program.as_str() {
            "vscode" => "vscode://file/%file%:%line%:%column%",
            "zed" => "zed://file/%file%:%line%:%column%",
            _ => return None,
        };

        tracing::debug!("Auto-detected editor URL from TERM_PROGRAM={term_program}");

        return Some(url.to_string());
    }

    None
}

/// Configuration file format. Order of variants is the precedence order used during
/// auto-discovery within a directory: TOML wins over YAML wins over JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfigFormat {
    Toml,
    Yaml,
    Json,
}

impl ConfigFormat {
    pub(crate) const ALL: &'static [ConfigFormat] = &[ConfigFormat::Toml, ConfigFormat::Yaml, ConfigFormat::Json];

    /// Extensions matched for this format, in preference order.
    pub(crate) fn extensions(&self) -> &'static [&'static str] {
        match self {
            ConfigFormat::Toml => &["toml"],
            ConfigFormat::Yaml => &["yaml", "yml"],
            ConfigFormat::Json => &["json"],
        }
    }

    /// Detect format from a file path's extension; returns `None` if unrecognised.
    pub(crate) fn for_path(path: &Path) -> Option<ConfigFormat> {
        let ext = path.extension().and_then(|e| e.to_str())?;
        for f in Self::ALL {
            if f.extensions().iter().any(|x| x.eq_ignore_ascii_case(ext)) {
                return Some(*f);
            }
        }
        None
    }

    /// Parse raw file content into a generic `serde_json::Value` tree using the right serde
    /// driver. We use `serde_json::Value` as the universal merge type because it covers TOML,
    /// YAML, and JSON (TOML datetimes get coerced to strings, which is fine — Configuration
    /// doesn't have datetime fields). `path` is included in error messages.
    pub(crate) fn parse_to_value(&self, content: &str, path: &Path) -> Result<Value, Error> {
        match self {
            ConfigFormat::Toml => toml::from_str::<Value>(content)
                .map_err(|e| Error::ParseConfigFile { path: path.to_path_buf(), source: Box::new(e) }),
            ConfigFormat::Yaml => serde_norway::from_str::<Value>(content)
                .map_err(|e| Error::ParseConfigFile { path: path.to_path_buf(), source: Box::new(e) }),
            ConfigFormat::Json => serde_json::from_str::<Value>(content)
                .map_err(|e| Error::ParseConfigFile { path: path.to_path_buf(), source: Box::new(e) }),
        }
    }
}

/// Recursively load a config file into its merged `serde_json::Value` representation.
///
/// Each layer's `extends` directive is processed before the layer's own values are applied,
/// so the precedence order is: defaults < extends[0] < extends[1] < … < this file's keys.
/// `extends` paths are resolved relative to the directory of the file declaring them (not
/// against cwd) — important when running with `--config some/dir/config.toml`.
fn load_layer(path: &Path, format: ConfigFormat, visited: &mut HashSet<PathBuf>) -> Result<Value, Error> {
    let canonical = path.canonicalize().map_err(|e| Error::ReadConfigFile { path: path.to_path_buf(), source: e })?;
    if visited.contains(&canonical) {
        return Err(Error::CircularExtends(canonical));
    }
    visited.insert(canonical);

    let content =
        std::fs::read_to_string(path).map_err(|e| Error::ReadConfigFile { path: path.to_path_buf(), source: e })?;
    let mut value = format.parse_to_value(&content, path)?;

    let base_dir = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };

    // Runs per layer. After the merge, the file each value came from is lost.
    expand_directory_placeholder(&mut value, base_dir);

    let extends = extract_extends(&mut value, path)?;
    if extends.is_empty() {
        return Ok(value);
    }

    let mut accumulator = Value::Object(serde_json::Map::new());
    for entry in &extends {
        match resolve_extends_entry(entry, base_dir, path)? {
            Some((resolved_path, resolved_format)) => {
                tracing::debug!("Extending configuration from {}.", resolved_path.display());
                let parent_value = load_layer(&resolved_path, resolved_format, visited)?;
                merge_into(&mut accumulator, parent_value);
            }
            None => {
                tracing::warn!(
                    "Configuration `extends` entry `{}` (resolved relative to `{}`) is a directory \
                     without a `mago.toml`/`mago.yaml`/`mago.yml`/`mago.json` — skipping.",
                    entry,
                    base_dir.display()
                );
            }
        }
    }

    merge_into(&mut accumulator, value);

    Ok(accumulator)
}

/// Pop the `extends` key off the top-level table and normalise it to a list of strings.
/// Errors if it's present but not a string or array of strings.
fn extract_extends(value: &mut Value, path: &Path) -> Result<Vec<String>, Error> {
    let Some(obj) = value.as_object_mut() else {
        return Ok(Vec::new());
    };
    let Some(raw) = obj.remove("extends") else {
        return Ok(Vec::new());
    };

    match raw {
        Value::String(s) => Ok(vec![s]),
        Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for v in arr {
                match v {
                    Value::String(s) => out.push(s),
                    other => {
                        return Err(Error::InvalidExtendsEntry {
                            path: path.to_path_buf(),
                            reason: format!("expected string, got {}", json_value_kind(&other)),
                        });
                    }
                }
            }
            Ok(out)
        }
        other => Err(Error::InvalidExtendsEntry {
            path: path.to_path_buf(),
            reason: format!("expected string or array of strings, got {}", json_value_kind(&other)),
        }),
    }
}

/// Resolve a single `extends` entry against `base_dir` (the directory of the file declaring
/// the extends). Returns `None` if the entry is a directory with no recognised config file
/// inside (caller logs a warning and skips). Returns an error if the entry doesn't exist or
/// has an unrecognised extension.
///
/// An entry that starts with [`COMPOSER_PREFIX`] is for an installed Composer package, see
/// [`resolve_composer_entry`]. Every other entry is a path.
fn resolve_extends_entry(
    entry: &str,
    base_dir: &Path,
    declaring_file: &Path,
) -> Result<Option<(PathBuf, ConfigFormat)>, Error> {
    let resolved = match entry.strip_prefix(COMPOSER_PREFIX) {
        Some(package_entry) => resolve_composer_entry(entry, package_entry, base_dir, declaring_file)?,
        None => {
            let entry_path = Path::new(entry);
            if entry_path.is_absolute() { entry_path.to_path_buf() } else { base_dir.join(entry_path) }
        }
    };

    let metadata = std::fs::metadata(&resolved).map_err(|e| Error::ExtendsTargetNotFound {
        entry: entry.to_string(),
        resolved: resolved.clone(),
        source: e,
    })?;

    if metadata.is_dir() {
        // Reuse a single PathBuf; only its trailing extension changes per probe.
        let mut candidate = resolved.join(CONFIGURATION_FILE_NAME);
        for format in ConfigFormat::ALL {
            for ext in format.extensions() {
                candidate.set_extension(ext);
                if candidate.exists() {
                    return Ok(Some((candidate, *format)));
                }
            }
        }

        return Ok(None);
    }

    let format =
        ConfigFormat::for_path(&resolved).ok_or_else(|| Error::UnsupportedConfigExtension(resolved.clone()))?;
    Ok(Some((resolved, format)))
}

/// Placeholder for the directory of the configuration file it's written in.
const DIRECTORY_PLACEHOLDER: &str = "%dir%";

/// Replace [`DIRECTORY_PLACEHOLDER`] in the extension host settings of one layer with the
/// absolute path of `base_dir`, the directory of that layer's file.
///
/// Covers every `command` element, `working-directory` and every `environment` value of each
/// `extension-hosts.<name>` table. With it, a worker script kept next to a shared configuration
/// can be started from that configuration's command, wherever the extending file is. Other
/// relative command elements are still resolved from the root configuration, see
/// [`ExtensionHostConfiguration::worker_command`].
fn expand_directory_placeholder(value: &mut Value, base_dir: &Path) {
    let Some(hosts) = value.get_mut("extension-hosts").and_then(Value::as_object_mut) else {
        return;
    };

    let mut directory: Option<String> = None;
    let mut expand = |setting: &mut Value| {
        let Value::String(setting) = setting else {
            return;
        };

        if !setting.contains(DIRECTORY_PLACEHOLDER) {
            return;
        }

        let directory = directory.get_or_insert_with(|| {
            std::path::absolute(base_dir).unwrap_or_else(|_| base_dir.to_path_buf()).to_string_lossy().into_owned()
        });

        *setting = setting.replace(DIRECTORY_PLACEHOLDER, directory);
    };

    for host in hosts.values_mut() {
        if let Some(command) = host.get_mut("command").and_then(Value::as_array_mut) {
            command.iter_mut().for_each(&mut expand);
        }

        if let Some(working_directory) = host.get_mut("working-directory") {
            expand(working_directory);
        }

        if let Some(environment) = host.get_mut("environment").and_then(Value::as_object_mut) {
            environment.values_mut().for_each(&mut expand);
        }
    }
}

/// Recursively merge `source` into `target`. Object keys from `source` override / merge with
/// `target`'s. Arrays are concatenated (target first, source second), except the positional ones
/// named by [`is_positional_array`], which `source` replaces. Scalars in `source` replace scalars
/// in `target`.
fn merge_into(target: &mut Value, source: Value) {
    let mut path = Vec::new();
    merge_value_into(target, source, &mut path);
}

/// Whether the array at `path` is an argv, whose elements derive their meaning
/// from their position, rather than an additive set like `source.excludes`.
///
/// Positional arrays are replaced by the later layer, like scalars.
fn is_positional_array(path: &[String]) -> bool {
    // `extension-hosts.<name>.command`
    path.len() == 3 && path[0] == "extension-hosts" && path[2] == "command"
}

fn merge_value_into(target: &mut Value, source: Value, path: &mut Vec<String>) {
    use serde_json::Value;
    match (target, source) {
        (Value::Object(t), Value::Object(s)) => {
            for (k, v) in s {
                match t.get_mut(&k) {
                    Some(existing) => {
                        path.push(k);
                        merge_value_into(existing, v, path);
                        path.pop();
                    }
                    None => {
                        t.insert(k, v);
                    }
                }
            }
        }
        (target @ Value::Array(_), source @ Value::Array(_)) if is_positional_array(path) => {
            *target = source;
        }
        (Value::Array(t), Value::Array(s)) => {
            t.extend(s);
        }
        (target, source) => {
            *target = source;
        }
    }
}

fn json_value_kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Parse a boolean from an env var. Accepts: 1/0, true/false, yes/no, on/off (any case).
fn parse_bool(s: &str) -> Result<bool, std::io::Error> {
    let trimmed = s.trim();
    if trimmed == "1"
        || trimmed.eq_ignore_ascii_case("true")
        || trimmed.eq_ignore_ascii_case("yes")
        || trimmed.eq_ignore_ascii_case("on")
    {
        return Ok(true);
    }

    if trimmed.is_empty()
        || trimmed == "0"
        || trimmed.eq_ignore_ascii_case("false")
        || trimmed.eq_ignore_ascii_case("no")
        || trimmed.eq_ignore_ascii_case("off")
    {
        return Ok(false);
    }

    Err(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("invalid boolean: `{s}`")))
}
