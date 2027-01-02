use std::collections::BTreeMap;
use std::env::home_dir;
use std::num::NonZeroUsize;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use mago_extension::WorkerCommand;
use mago_extension::WorkerPoolOptions;
use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;
use xxhash_rust::xxh3::xxh3_64;
use xxhash_rust::xxh3::xxh3_64_with_seed;

const CACHE_DIRECTORY_VARIABLE: &str = "MAGO_EXTENSION_CACHE_DIR";
const DEFAULT_MAXIMUM_PAYLOAD_SIZE: usize = 64 * 1024 * 1024;
const DEFAULT_REQUEST_TIMEOUT_MS: u64 = 30_000;
const DEFAULT_SHUTDOWN_TIMEOUT_MS: u64 = 250;
const DEFAULT_STDERR_TAIL_SIZE: usize = 64 * 1024;

/// Configuration for one external extension host pool.
///
/// One command is replicated into a pool of identical worker processes. Every
/// worker in that pool advertises the same set of logical extensions, and each
/// extension may expose both linter rules and analyzer capabilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct ExtensionHostConfiguration {
    /// Whether this extension host is active.
    pub enabled: bool,

    /// Program and arguments used to start each worker, without shell parsing.
    ///
    /// The first element is the executable. Remaining elements are passed as
    /// literal arguments. A bare executable name is resolved through `PATH`;
    /// a relative path with a directory component is resolved from the
    /// effective configuration file's directory.
    ///
    /// `%dir%` in any element is replaced with the absolute directory of the
    /// configuration file with the command, which may be a file reached
    /// through `extends`.
    pub command: Vec<String>,

    /// Number of worker processes.
    ///
    /// Zero uses an adaptive pool that can grow to Mago's global thread count.
    /// A non-zero value starts exactly that many workers.
    pub workers: usize,

    /// Working directory for workers.
    ///
    /// Relative paths resolve from the effective configuration file's
    /// directory. When omitted, that directory itself is used. `%dir%` is
    /// replaced as in `command`.
    pub working_directory: Option<PathBuf>,

    /// Environment variables added to or replacing inherited values.
    ///
    /// `%dir%` in a value is replaced as in `command`.
    pub environment: BTreeMap<String, String>,

    /// Whether workers inherit Mago's process environment.
    pub inherit_environment: bool,

    /// Maximum bytes accepted in one extension protocol frame.
    pub maximum_payload_size: usize,

    /// Maximum duration of one request, in milliseconds.
    pub request_timeout_ms: u64,

    /// Grace period for worker shutdown, in milliseconds.
    pub shutdown_timeout_ms: u64,

    /// Number of trailing worker stderr bytes retained for diagnostics.
    pub stderr_tail_size: usize,

    #[serde(skip)]
    #[schemars(skip)]
    base_directory: PathBuf,

    #[serde(skip)]
    #[schemars(skip)]
    cache_directory: Option<PathBuf>,
}

fn cache_root() -> Option<PathBuf> {
    let variable = |name| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());

    variable("XDG_CACHE_HOME")
        .or_else(|| if cfg!(windows) { variable("LOCALAPPDATA") } else { None })
        .or_else(|| home_dir().filter(|home| home.is_absolute()).map(|home| home.join(".cache")))
}

impl Default for ExtensionHostConfiguration {
    fn default() -> Self {
        Self {
            enabled: true,
            command: Vec::new(),
            workers: 0,
            working_directory: None,
            environment: BTreeMap::new(),
            inherit_environment: true,
            maximum_payload_size: DEFAULT_MAXIMUM_PAYLOAD_SIZE,
            request_timeout_ms: DEFAULT_REQUEST_TIMEOUT_MS,
            shutdown_timeout_ms: DEFAULT_SHUTDOWN_TIMEOUT_MS,
            stderr_tail_size: DEFAULT_STDERR_TAIL_SIZE,
            base_directory: PathBuf::new(),
            cache_directory: None,
        }
    }
}

impl ExtensionHostConfiguration {
    pub(super) fn normalize(&mut self, name: &str, base_directory: &Path) -> Result<(), String> {
        self.base_directory = base_directory.to_path_buf();
        self.cache_directory =
            cache_root().filter(|_| !self.environment.contains_key(CACHE_DIRECTORY_VARIABLE)).map(|root| {
                let base = xxh3_64(base_directory.as_os_str().as_encoded_bytes());
                root.join(format!("mago/extensions/{:016x}", xxh3_64_with_seed(name.as_bytes(), base)))
            });

        if !self.enabled {
            return Ok(());
        }

        if self.command.first().is_none_or(String::is_empty) {
            return Err(format!("extension host `{name}` must define a non-empty command"));
        }

        if self.maximum_payload_size == 0 || self.maximum_payload_size > u32::MAX as usize {
            return Err(format!("extension host `{name}` maximum-payload-size must be between 1 and {}", u32::MAX));
        }

        if self.request_timeout_ms == 0 {
            return Err(format!("extension host `{name}` request-timeout-ms must be greater than zero"));
        }

        Ok(())
    }

    #[must_use]
    pub fn cache_directory(&self) -> Option<&Path> {
        self.cache_directory.as_deref()
    }

    /// Returns the fixed pool size or the adaptive pool's worker ceiling.
    #[must_use]
    pub fn worker_count(&self, mago_threads: usize) -> NonZeroUsize {
        NonZeroUsize::new(if self.workers == 0 { mago_threads } else { self.workers }).unwrap_or(NonZeroUsize::MIN)
    }

    /// Builds the shell-free command used for every worker process.
    ///
    /// Returns `None` only for a disabled host without a command.
    #[must_use]
    pub fn worker_command(&self, cache_directory: Option<&Path>) -> Option<WorkerCommand> {
        let program = self.command.first()?;
        let program_path = Path::new(program);
        let program = if program_path.is_relative() && program_path.components().count() > 1 {
            self.base_directory.join(program_path).into_os_string()
        } else {
            program.as_str().into()
        };

        let working_directory = self
            .working_directory
            .as_deref()
            .map_or_else(|| self.base_directory.clone(), |directory| self.resolve_path(directory));
        let mut command = WorkerCommand::new(program)
            .with_arguments(self.command.iter().skip(1).map(String::as_str))
            .with_current_directory(working_directory)
            .with_clear_environment(!self.inherit_environment);
        if let Some(directory) = cache_directory {
            command = command.with_environment(CACHE_DIRECTORY_VARIABLE, directory);
        }
        for (key, value) in &self.environment {
            command = command.with_environment(key, value);
        }

        Some(command)
    }

    /// Builds the process and protocol limits for this host's worker pool.
    #[must_use]
    pub fn worker_pool_options(&self) -> WorkerPoolOptions {
        WorkerPoolOptions {
            maximum_payload_size: self.maximum_payload_size,
            request_timeout: Duration::from_millis(self.request_timeout_ms),
            shutdown_timeout: Duration::from_millis(self.shutdown_timeout_ms),
            stderr_tail_size: self.stderr_tail_size,
        }
    }

    fn resolve_path(&self, path: &Path) -> PathBuf {
        if path.is_relative() { self.base_directory.join(path) } else { path.to_path_buf() }
    }
}
