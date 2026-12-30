use std::sync::Arc;
use std::sync::OnceLock;

use mago_database::file::File;
use mago_database::membership::PathExclusions;
use mago_linter::external::ExternalLintError;
use mago_linter::external::ExternalLinter;
use mago_linter::registry::RuleRegistry;
use mago_linter::settings::Settings as LinterSettings;
use mago_syntax::settings::ParserSettings;

#[derive(Debug)]
pub struct LinterContext {
    pub settings: LinterSettings,
    pub parser_settings: ParserSettings,
    pub registry: Option<Arc<RuleRegistry>>,
    pub excludes: PathExclusions,
    pub external: Option<ExternalLinter>,
    /// Why `external` failed. Files then use only the built-in rules.
    pub(crate) external_failure: OnceLock<ExternalLintError>,
}

impl LinterContext {
    #[must_use]
    pub fn new(settings: LinterSettings, parser_settings: ParserSettings, enabled: bool) -> Self {
        let registry = enabled.then(|| Arc::new(RuleRegistry::build(&settings, None, false)));
        Self {
            settings,
            parser_settings,
            registry,
            excludes: PathExclusions::default(),
            external: None,
            external_failure: OnceLock::new(),
        }
    }

    #[must_use]
    pub fn with_excludes(self, excludes: PathExclusions) -> Self {
        Self { excludes, ..self }
    }

    #[must_use]
    pub fn with_external(self, external: Option<ExternalLinter>) -> Self {
        Self { external, ..self }
    }

    #[must_use]
    pub fn registry_for(&self, file: &File) -> Option<&Arc<RuleRegistry>> {
        self.registry.as_ref().filter(|_| file.file_type.is_host() && !self.excludes.excludes_file(file))
    }
}
