use std::process::ExitCode;

use clap::Parser;

use tokio::runtime::Builder;

use crate::config::Configuration;
use crate::config::LoadOptions;
use crate::error::Error;
use crate::language_server::ServerConfig;

#[derive(Parser, Debug)]
#[command(
    name = "language-server",
    about = "Start the Mago language server (LSP over stdio). Experimental.",
    long_about = indoc::indoc! {r"
        Start the Mago language server, speaking LSP over stdio. Editors
        invoke this as a child process and route their requests through it.

        Disable subsystems with --no-analyzer, --no-linter, --no-guard, or --no-formatter.
        Syntax checks and declaration scanning remain enabled. Disable individual
        providers through [language-server].disable in mago.toml.

        This command is experimental and not stable. Its features, flags and
        behaviour may change in any release. It becomes stable in Mago 2.0.

        See https://mago.carthage.software/latest/en/tools/language-server/ for editor setup.
    "}
)]
pub struct LanguageServerCommand {
    /// Disable the static analyzer.
    ///
    /// Skip body analysis and type diagnostics. Keep declaration scanning,
    /// syntax checks, and basic navigation. Inferred member types are unavailable;
    /// signature help, type and call hierarchies, inlay hints, and code lenses
    /// are disabled.
    #[arg(long, default_value_t = false)]
    pub no_analyzer: bool,

    /// Disable the linter.
    ///
    /// Skip lint rules and their fixes. Syntax diagnostics and other code
    /// actions remain available, even when the analyzer is also disabled.
    #[arg(long, default_value_t = false)]
    pub no_linter: bool,

    /// Disable the architectural guard.
    #[arg(long, default_value_t = false)]
    pub no_guard: bool,

    /// Disable the formatter.
    ///
    /// Disable document and range formatting.
    #[arg(long, default_value_t = false)]
    pub no_formatter: bool,
}

impl LanguageServerCommand {
    pub fn execute(self, configuration: Configuration, launch: LoadOptions) -> Result<ExitCode, Error> {
        tracing::warn!(
            "The language server is experimental and may change in any release. It becomes stable in Mago 2.0."
        );

        let config = ServerConfig {
            analyzer: !self.no_analyzer,
            linter: !self.no_linter,
            guard: !self.no_guard,
            formatter: !self.no_formatter,
            configuration,
            launch,
        };

        let runtime = Builder::new_multi_thread().enable_all().build().map_err(Error::BuildingRuntime)?;
        match runtime.block_on(crate::language_server::run(config)) {
            Ok(()) => Ok(ExitCode::SUCCESS),
            Err(error) => {
                tracing::error!(%error, "language server stopped");
                Ok(ExitCode::FAILURE)
            }
        }
    }
}
