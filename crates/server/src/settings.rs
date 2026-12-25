use std::sync::Arc;

use mago_analyzer::plugin::PluginRegistry;
use mago_analyzer::settings::Settings as AnalyzerSettings;
use mago_database::membership::PathExclusions;
use mago_formatter::settings::FormatSettings;
use mago_linter::external::ExternalLinter;
use mago_linter::settings::Settings as LinterSettings;
use mago_php_version::PHPVersion;
use mago_syntax::settings::ParserSettings;

use crate::guard::GuardContext;
use crate::suppressions::Suppressions;

/// With the analyzer off, answers that need inferred types are empty.
#[derive(Debug, Clone, Copy)]
pub struct Features {
    pub analyzer: bool,
    pub linter: bool,
    pub formatter: bool,
}

#[derive(Debug)]
pub struct Settings {
    /// The PHP language version every subsystem targets. Must match
    /// [`AnalyzerSettings::version`].
    pub php_version: PHPVersion,
    pub features: Features,
    pub parser: ParserSettings,
    pub analyzer: AnalyzerSettings,
    pub linter: LinterSettings,
    pub formatter: FormatSettings,
    pub guard: Option<GuardContext>,
    pub plugin_registry: Arc<PluginRegistry>,
    pub fallback_registry: Option<Arc<PluginRegistry>>,
    pub external_linter: Option<ExternalLinter>,
    pub excludes: Excludes,
    pub suppressions: Suppressions,
}

/// Excluded files stay in the workspace, so queries still reach them. Only that subsystem's output is withheld.
#[derive(Debug, Clone, Default)]
pub struct Excludes {
    pub analyzer: PathExclusions,
    pub linter: PathExclusions,
    pub formatter: PathExclusions,
}
