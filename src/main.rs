//! Mago - The Oxidized PHP Toolchain
//!
//! A blazing fast linter, formatter, and static analyzer for PHP, written in Rust.
//!
//! # Architecture
//!
//! The CLI is organized into several layers:
//!
//! - **Command Layer** ([`commands`]): Command-line interface and argument parsing
//! - **Configuration Layer** ([`config`]): Loading and merging configuration from files and environment
//! - **Service Layer** ([`service`]): Business logic for analysis, linting, formatting, and guarding
//! - **Baseline Layer** ([`baseline`]): Issue baseline management for incremental adoption
//!
//! # Commands
//!
//! Mago provides several commands for different tasks:
//!
//! - `mago init`: Initialize a new Mago configuration file
//! - `mago config`: Display the current configuration
//! - `mago lint`: Run linting rules on PHP code
//! - `mago analyze`: Perform static analysis
//! - `mago format`: Format PHP code
//! - `mago guard`: Enforce architectural rules
//! - `mago cst`: Display the concrete syntax tree
//! - `mago list-files`: List all files that would be processed
//! - `mago self-update`: Update Mago to the latest version
//! - `mago generate-completions`: Generate shell completion scripts
//!
//! # Configuration
//!
//! Configuration is loaded from multiple sources in order of precedence:
//!
//! 1. Command-line arguments
//! 2. Environment variables (prefixed with `MAGO_`)
//! 3. `mago.toml` file in the project directory
//! 4. Global configuration in `~/.config/mago/config.toml`
//! 5. Built-in defaults
//!
//! # Error Handling
//!
//! The CLI uses a custom [`Error`] type that provides detailed error messages and appropriate
//! exit codes. All errors are logged using the [`tracing`] framework before exiting.

use std::process::ExitCode;
use std::time::Duration;
use std::time::Instant;

use clap::CommandFactory;
use clap::Parser;
use tracing::Level;
use tracing::enabled;
use tracing::level_filters::LevelFilter;
use tracing::trace;

use crate::commands::CliArguments;
use crate::commands::MagoCommand;
use crate::config::Configuration;
use crate::config::LoadOptions;
use crate::consts::MAXIMUM_PHP_VERSION;
use crate::consts::MINIMUM_PHP_VERSION;
use crate::consts::VERSION;
use crate::error::Error;
use crate::utils::configure_colors;
use crate::utils::logger::initialize_logger;
use crate::version_check::VersionCheck;
use crate::version_check::VersionPin;

mod baseline;
mod commands;
mod config;
mod consts;
mod error;
mod extensions;
mod language_server;
mod macros;
#[cfg(all(target_os = "macos", not(feature = "dhat-heap")))]
mod memory;
mod prelude;
mod service;
mod updater;
mod utils;
mod version_check;

#[cfg(all(
    not(feature = "dhat-heap"),
    not(target_os = "macos"),
    any(target_os = "windows", target_env = "musl", target_env = "gnu")
))]
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(all(target_os = "macos", not(feature = "dhat-heap")))]
#[global_allocator]
static ALLOC: memory::Allocator = memory::Allocator::new();

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

#[cfg(all(
    feature = "dhat-heap",
    any(target_os = "macos", target_os = "windows", target_env = "musl", target_env = "gnu")
))]
use mimalloc as _;

/// Exit code for tool errors (configuration errors, parse errors, etc.)
///
/// This is distinct from `ExitCode::FAILURE` (1) which indicates issues were found.
/// Exit code 2 indicates the tool itself failed to complete its operation.
const EXIT_CODE_ERROR: u8 = 2;

/// Restores the default SIGPIPE behavior so output piped into `head` or `less` exits quietly.
///
/// Rust ignores SIGPIPE by default, turning writes to a closed pipe into EPIPE errors that make
/// `println!` panic. Restoring the default lets standard Unix pipe behavior terminate the process.
#[cfg(unix)]
fn reset_sigpipe() {
    // SAFETY: Resetting SIGPIPE to default (SIG_DFL) is safe.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

/// Windows has no SIGPIPE.
#[cfg(not(unix))]
fn reset_sigpipe() {}

/// The thread count from which transparent huge pages make `guard` slower.
#[cfg(target_os = "linux")]
const HUGE_PAGES_THREAD_LIMIT: usize = 16;

/// Turns transparent huge pages off for `guard` runs with many threads.
///
/// mimalloc asks the kernel for huge pages on every mapping. With many threads, the page faults
/// for those pages cost more time than the larger pages save. The other commands gain little or
/// nothing as a whole, so they keep them.
#[cfg(target_os = "linux")]
fn limit_huge_pages(command: &MagoCommand, threads: usize) {
    if threads < HUGE_PAGES_THREAD_LIMIT || !matches!(command, MagoCommand::Guard(_)) {
        return;
    }

    // SAFETY: `PR_SET_THP_DISABLE` sets a flag of this process and reads no memory.
    unsafe {
        libc::prctl(
            libc::PR_SET_THP_DISABLE,
            1 as libc::c_ulong,
            0 as libc::c_ulong,
            0 as libc::c_ulong,
            0 as libc::c_ulong,
        );
    }
}

/// Only Linux has this switch.
#[cfg(not(target_os = "linux"))]
fn limit_huge_pages(_command: &MagoCommand, _threads: usize) {}

/// Entry point for the Mago CLI application.
///
/// This function initializes the heap profiler (if enabled), runs the main application logic,
/// and handles any errors by logging them and returning an appropriate exit code.
///
/// # Exit Codes
///
/// - `0` ([`ExitCode::SUCCESS`]): Command completed successfully with no issues found
/// - `1` ([`ExitCode::FAILURE`]): Issues were found at or above the minimum fail level
/// - `2` ([`EXIT_CODE_ERROR`]): Tool error occurred (configuration, parsing, I/O, etc.)
///
/// # Error Handling
///
/// All errors are logged using the [`tracing`] framework with full error context before
/// exiting with exit code 2.
pub fn main() -> ExitCode {
    // Captured before anything else so the elapsed counter spans the whole
    // process lifetime. The logger isn't initialized yet, so the eventual
    // trace event is emitted from inside `run` once tracing is wired up;
    // telemetry in this function only matters when `MAGO_LOG=trace`.
    let main_start = Instant::now();
    reset_sigpipe();

    #[cfg(feature = "dhat-heap")]
    let _profiler = dhat::Profiler::new_heap();

    let code = run(main_start).unwrap_or_else(|error| {
        tracing::error!("{}", error);
        tracing::trace!("Exiting with error code due to: {:#?}", error);

        ExitCode::from(EXIT_CODE_ERROR)
    });

    // Note: this trace event may not actually emit because destructors of the
    // tracing subscriber run at process exit. It's still useful when the
    // subscriber is configured to flush eagerly.
    if enabled!(Level::TRACE) {
        trace!("total process time: {:?}", main_start.elapsed());
    }

    #[cfg(all(unix, not(any(feature = "dhat-heap", mago_instrumented))))]
    exit_without_teardown(code);

    code
}

/// Exits right away, leaving memory and other process resources for the OS to reclaim.
#[cfg(all(unix, not(any(feature = "dhat-heap", mago_instrumented))))]
fn exit_without_teardown(code: ExitCode) {
    use std::io::Write;

    let Some(status) = (0..=u8::MAX).find(|status| ExitCode::from(*status) == code) else {
        return;
    };

    if std::io::stdout().flush().is_err() || std::io::stderr().flush().is_err() {
        return;
    }

    // SAFETY: standard streams are flushed and no other state needs to outlive the process.
    unsafe { libc::_exit(i32::from(status)) }
}

/// Core application logic for the Mago CLI.
///
/// This function handles the complete lifecycle of a Mago command:
///
/// 1. **Parse Arguments**: Uses [`clap`] to parse command-line arguments
/// 2. **Initialize Logging**: Sets up the tracing subscriber based on environment and flags
/// 3. **Handle Self-Update**: Special case for the self-update command (no config needed)
/// 4. **Load Configuration**: Merges configuration from files, environment, and arguments
/// 5. **Validate PHP Version**: Ensures the configured PHP version is supported
/// 6. **Initialize Thread Pool**: Configures Rayon for parallel processing
/// 7. **Execute Command**: Dispatches to the appropriate command handler
///
/// # Returns
///
/// - `Ok(ExitCode)` if the command completed (success or expected failure)
/// - `Err(Error)` if an unexpected error occurred
///
/// # Errors
///
/// Returns [`Error`] for various failure conditions:
///
/// - Invalid command-line arguments
/// - Configuration file parsing errors
/// - Unsupported PHP version
/// - Thread pool initialization failure
/// - Command execution errors
#[inline(always)]
pub fn run(main_start: Instant) -> Result<ExitCode, Error> {
    // The tracing subscriber isn't set up until `initialize_logger` runs, so
    // any `enabled!(Level::TRACE)` checks *before* that point resolve against
    // the default (off) subscriber and elide their work as intended. Once the
    // logger is configured, subsequent checks in this function correctly
    // reflect the user's `MAGO_LOG` setting.

    let clap_start = Instant::now();
    let arguments = CliArguments::parse();
    #[cfg(all(target_os = "macos", not(feature = "dhat-heap")))]
    if matches!(arguments.command, MagoCommand::LanguageServer(_)) {
        ALLOC.enable_language_server();
    }

    let clap_duration = clap_start.elapsed();

    if matches!(arguments.command, MagoCommand::Version) {
        print!("{}", CliArguments::command().render_version());

        return Ok(ExitCode::SUCCESS);
    }

    // Configure global color settings based on the color choice.
    // This must be done before initializing the logger or any other
    // component that uses colors.
    configure_colors(arguments.colors);

    let logger_start = Instant::now();
    initialize_logger(
        if cfg!(debug_assertions) { LevelFilter::DEBUG } else { LevelFilter::INFO },
        "MAGO_LOG",
        arguments.colors,
    );
    let logger_duration = logger_start.elapsed();

    // From here on `enabled!(Level::TRACE)` reflects the real subscriber.
    let trace_enabled = enabled!(Level::TRACE);
    let pre_logger_elapsed =
        if trace_enabled { main_start.elapsed() - clap_duration - logger_duration } else { Duration::ZERO };

    let php_version = arguments.get_php_version()?;
    let CliArguments {
        workspace,
        config,
        threads,
        allow_unsupported_php_version,
        no_version_check,
        no_extensions,
        command,
        ..
    } = arguments;

    let options = LoadOptions {
        workspace,
        file: config,
        php_version,
        threads,
        allow_unsupported_php_version,
        no_version_check,
        no_extensions,
    };

    let config_load_start = trace_enabled.then(Instant::now);
    let configuration = options.load()?;
    let config_load_duration = config_load_start.map(|s| s.elapsed()).unwrap_or_default();

    if let MagoCommand::SelfUpdate(cmd) = command {
        return commands::self_update::execute(cmd, configuration.version);
    }

    check_project_version(&configuration)?;

    if !configuration.allow_unsupported_php_version {
        if configuration.php_version < MINIMUM_PHP_VERSION {
            return Err(Error::PHPVersionIsTooOld(MINIMUM_PHP_VERSION, configuration.php_version));
        }

        if configuration.php_version > MAXIMUM_PHP_VERSION {
            return Err(Error::PHPVersionIsTooNew(MAXIMUM_PHP_VERSION, configuration.php_version));
        }
    }

    limit_huge_pages(&command, configuration.threads);

    let rayon_init_start = trace_enabled.then(Instant::now);
    rayon::ThreadPoolBuilder::new()
        .num_threads(configuration.threads)
        .stack_size(configuration.stack_size)
        .build_global()?;
    let rayon_init_duration = rayon_init_start.map(|s| s.elapsed()).unwrap_or_default();

    if trace_enabled {
        trace!("Process startup (dyld and runtime init) took {:?}.", pre_logger_elapsed);
        trace!("CLI arguments parsed in {:?}.", clap_duration);
        trace!("Logger initialized in {:?}.", logger_duration);
        trace!("Configuration loaded in {:?}.", config_load_duration);
        trace!("Rayon thread pool built in {:?}.", rayon_init_duration);
        trace!("Ready to dispatch command after {:?}.", main_start.elapsed());
    }

    let command_start = trace_enabled.then(Instant::now);
    let result = match command {
        MagoCommand::Init(cmd) => cmd.execute(configuration, None),
        MagoCommand::Config(cmd) => cmd.execute(configuration),
        MagoCommand::Extension(cmd) => cmd.execute(configuration),
        MagoCommand::ListFiles(cmd) => cmd.execute(configuration, arguments.colors),
        MagoCommand::Lint(cmd) => cmd.execute(configuration, arguments.colors).map(|outcome| outcome.exit_code),
        MagoCommand::TwigLint(cmd) => cmd.execute(configuration, arguments.colors).map(|outcome| outcome.exit_code),
        MagoCommand::Format(cmd) => cmd.execute(configuration, arguments.colors).map(|outcome| outcome.exit_code),
        MagoCommand::TwigFormat(cmd) => cmd.execute(configuration, arguments.colors).map(|outcome| outcome.exit_code),
        MagoCommand::Fix(cmd) => cmd.execute(configuration, arguments.colors),
        MagoCommand::Cst(cmd) => cmd.execute(configuration, arguments.colors),
        MagoCommand::Analyze(cmd) => cmd.execute(configuration, arguments.colors).map(|outcome| outcome.exit_code),
        MagoCommand::Guard(cmd) => cmd.execute(configuration, arguments.colors).map(|outcome| outcome.exit_code),
        MagoCommand::InspectBaseline(cmd) => cmd.execute(configuration, arguments.colors),
        MagoCommand::GenerateCompletions(cmd) => cmd.execute(),
        MagoCommand::LanguageServer(cmd) => cmd.execute(configuration, options),
        MagoCommand::SelfUpdate(_) => {
            unreachable!("The self-update command should have been handled before this point.")
        }
        MagoCommand::Version => {
            unreachable!("The version command should have been handled before this point.")
        }
    };

    if let Some(start) = command_start {
        trace!("Command finished in {:?}.", start.elapsed());
        trace!("Total time spent inside main so far: {:?}.", main_start.elapsed());
    }

    result
}

/// Verifies that the installed mago binary satisfies the `version` pin in
/// `mago.toml`, if one is set.
fn check_project_version(configuration: &Configuration) -> Result<(), Error> {
    let Some(pin_string) = configuration.version.as_deref() else {
        // TODO(azjezz): we should start emitting a warning here when nearing version 2.0
        return Ok(());
    };

    let pin = VersionPin::parse(pin_string)?;
    let result = pin.check(VERSION)?;

    match result {
        VersionCheck::Match => Ok(()),
        VersionCheck::MajorDrift => {
            let installed_major = VERSION.split('.').next().unwrap_or(VERSION);
            tracing::error!("Major versions may have incompatible config schemas; refusing to run.");
            tracing::error!("Run `mago self-update --to-project-version` to sync to the pinned major.");
            tracing::error!(
                "Or reinstall the matching binary, or bump `version` in mago.toml to `{installed_major}` once you have reviewed the changelog."
            );

            Err(Error::ProjectMajorVersionMismatch(pin.to_string(), VERSION.to_string()))
        }
        VersionCheck::MinorDrift | VersionCheck::PatchDrift => {
            if configuration.no_version_check {
                return Ok(());
            }

            if result.is_fatal(configuration.version_drift_fail_level) {
                tracing::error!("mago.toml is pinned to `{pin}` but the installed mago binary is `{VERSION}`.");
                tracing::error!("Run `mago self-update --to-project-version` to sync.");
                tracing::error!("Pass `--no-version-check` or set `MAGO_NO_VERSION_CHECK=1` to bypass this check.");

                return Err(Error::ProjectVersionMismatch(pin.to_string(), VERSION.to_string()));
            }

            tracing::warn!("mago.toml is pinned to `{pin}` but the installed mago binary is `{VERSION}`.");
            tracing::warn!("Run `mago self-update --to-project-version` to sync.");
            tracing::warn!("Pass `--no-version-check` or set `MAGO_NO_VERSION_CHECK=1` to silence this warning.");

            Ok(())
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use clap::Parser;

    use super::HUGE_PAGES_THREAD_LIMIT;
    use super::limit_huge_pages;
    use crate::commands::CliArguments;

    fn huge_pages_are_off() -> bool {
        // SAFETY: `PR_GET_THP_DISABLE` reads a flag of this process and reads no memory.
        let state = unsafe {
            libc::prctl(
                libc::PR_GET_THP_DISABLE,
                0 as libc::c_ulong,
                0 as libc::c_ulong,
                0 as libc::c_ulong,
                0 as libc::c_ulong,
            )
        };

        state == 1
    }

    #[test]
    fn huge_pages_go_off_only_for_guard_with_many_threads() {
        let guard = CliArguments::parse_from(["mago", "guard"]).command;
        let lint = CliArguments::parse_from(["mago", "lint"]).command;
        let was_off = huge_pages_are_off();

        limit_huge_pages(&guard, HUGE_PAGES_THREAD_LIMIT - 1);
        assert_eq!(huge_pages_are_off(), was_off);

        limit_huge_pages(&lint, HUGE_PAGES_THREAD_LIMIT);
        assert_eq!(huge_pages_are_off(), was_off);

        limit_huge_pages(&guard, HUGE_PAGES_THREAD_LIMIT);
        assert!(huge_pages_are_off());
    }
}
