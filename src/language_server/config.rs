use crate::config::Configuration;
use crate::config::LoadOptions;
use crate::config::language_server::Provider;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub analyzer: bool,

    pub linter: bool,

    pub guard: bool,

    pub formatter: bool,

    pub configuration: Configuration,

    /// The options `configuration` was loaded with, to reload it when its files change.
    /// An explicit `--workspace` takes precedence over the client's `rootUri`, so the
    /// bootstrap honours the same root as `mago lint` / `mago analyze`.
    pub launch: LoadOptions,
}

impl ServerConfig {
    pub fn supports_provider(&self, provider: Provider) -> bool {
        match provider {
            Provider::Formatting | Provider::RangeFormatting => self.formatter,
            Provider::TypeDefinition
            | Provider::Implementation
            | Provider::TypeHierarchy
            | Provider::CallHierarchy
            | Provider::SignatureHelp
            | Provider::InlayHint
            | Provider::CodeLens => self.analyzer,
            _ => true,
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            analyzer: true,
            linter: true,
            guard: true,
            formatter: true,
            configuration: Configuration::from_workspace(std::env::current_dir().unwrap_or_default()),
            launch: LoadOptions::default(),
        }
    }
}
