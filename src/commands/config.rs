//! Configuration display command implementation.
//!
//! This module implements the `mago config` command, which displays the effective
//! configuration after merging all sources (files, environment variables, defaults).
//! This is a diagnostic tool essential for debugging configuration issues.
//!
//! # Configuration Merging
//!
//! Mago loads configuration from multiple sources in this precedence order:
//!
//! 1. **Command-line arguments** (highest precedence)
//! 2. **Environment variables** (prefixed with `MAGO_`)
//! 3. **Project config** (`./mago.toml`)
//! 4. **Global config** (`~/.config/mago/config.toml`)
//! 5. **Built-in defaults** (lowest precedence)
//!
//! # Output Format
//!
//! The command outputs configuration as JSON for easy parsing and readability.
//! Users can focus on specific sections or view defaults without any config files.
//!
//! # Use Cases
//!
//! - **Debugging**: Verify which settings are actually being used
//! - **Documentation**: See all available configuration options
//! - **CI Integration**: Extract configuration programmatically
//! - **Validation**: Confirm environment variables are being read correctly

use std::process::ExitCode;

use clap::Parser;
use clap::ValueEnum;
use serde_json::Value;

use crate::config::Configuration;
use crate::config::analyzer::AnalyzerConfiguration;
use crate::config::extension::ExtensionHostConfiguration;
use crate::config::formatter::FormatterConfiguration;
use crate::config::linter::LinterConfiguration;
use crate::config::parser::ParserConfiguration;
use crate::config::source::SourceConfiguration;
use crate::config::twig::TwigConfiguration;
use crate::config::twig_formatter::TwigFormatterConfiguration;
use crate::config::twig_linter::TwigLinterConfiguration;
use crate::consts::CURRENT_DIR;
use crate::consts::LOGICAL_CPUS;
use crate::error::Error;

/// Configuration sections that can be displayed individually.
///
/// This enum represents the major configuration sections in Mago's configuration
/// file. Each section configures a different aspect of Mago's behavior.
#[derive(ValueEnum, Debug, Clone, Copy)]
#[value(rename_all = "kebab-case")]
enum ConfigSection {
    Source,
    ExtensionHosts,
    Linter,
    Formatter,
    Twig,
    #[value(name = "twig.formatter")]
    TwigFormatter,
    #[value(name = "twig.linter")]
    TwigLinter,
    Analyzer,
    Parser,
    Baseline,
}

/// The schemas that `just regen-schemas` generates, compressed by the build script.
static SCHEMAS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/schemas.zst"));

fn schema(section: Option<ConfigSection>) -> Result<String, Error> {
    let schemas = zstd::decode_all(SCHEMAS).expect("Failed to decompress the embedded schemas");
    let schemas: Value = serde_json::from_slice(&schemas)?;
    let name = section.as_ref().and_then(ValueEnum::to_possible_value);
    let schema = &schemas[name.as_ref().map_or("configuration", |name| name.get_name())];

    Ok(serde_json::to_string_pretty(schema)?
        .replace("\"@threads\"", &LOGICAL_CPUS.to_string())
        .replace("\"@workspace\"", &serde_json::to_string(&*CURRENT_DIR)?))
}

/// Display the final, merged configuration that Mago is using.
///
/// This command is useful for debugging your setup. It prints the fully resolved
/// configuration, showing the combined result of your `mago.toml` file, any
/// environment variables, and the built-in default values.
#[derive(Parser, Debug)]
#[command(
    name = "config",
    about = "Display the current configuration that Mago is using.",
    long_about = "Display the final, merged configuration that Mago is using for this project.\n\n\
                  This command is invaluable for debugging your setup. It shows you the\n\
                  complete configuration that results from combining:\n\
                  • Built-in default values\n\
                  • Global configuration from ~/.mago.toml or $XDG_CONFIG_HOME/mago.toml\n\
                  • Project configuration from ./mago.toml\n\
                  • Environment variables (MAGO_*)\n\
                  • Command-line overrides\n\n\
                  Use --show to focus on a specific section, or --default to see\n\
                  what the defaults would be without any configuration files."
)]
pub struct ConfigCommand {
    /// Display only a specific section of the configuration.
    ///
    /// Instead of showing the entire configuration, focus on just one section.
    ///
    /// Available sections: source, extension-hosts, linter, formatter, analyzer,
    /// parser, and baseline.
    #[arg(long, value_enum)]
    show: Option<ConfigSection>,

    /// Show the default configuration values instead of the current ones.
    ///
    /// This ignores any configuration files and environment variables,
    /// showing only the built-in defaults that Mago would use if no
    /// configuration was provided.
    #[arg(long, default_value_t = false)]
    default: bool,

    /// Output JSON schema instead of configuration values.
    ///
    /// When this flag is set, the command outputs the JSON schema for the
    /// configuration structure instead of actual configuration values.
    /// This is useful for generating documentation, IDE integration, or
    /// validation tooling.
    #[arg(long, default_value_t = false)]
    schema: bool,
}

impl ConfigCommand {
    /// Executes the config display command.
    ///
    /// This method outputs the effective configuration as JSON, either for the
    /// entire configuration or a specific section. The output includes all merged
    /// settings from all sources unless `--default` is specified.
    ///
    /// # Behavior
    ///
    /// - If `--default` is set, shows built-in defaults only
    /// - If `--show <section>` is set, displays only that section
    /// - Otherwise, displays the complete merged configuration
    ///
    /// # Arguments
    ///
    /// * `configuration` - The fully merged configuration to display
    ///
    /// # Returns
    ///
    /// Always returns `Ok(ExitCode::SUCCESS)` since displaying configuration
    /// cannot fail (serialization to JSON is infallible for these types).
    ///
    /// # Output
    ///
    /// The configuration is serialized to pretty-printed JSON and written to stdout.
    /// This format is both human-readable and machine-parseable.
    pub fn execute(self, configuration: Configuration) -> Result<ExitCode, Error> {
        let json = if self.schema {
            schema(self.show)?
        } else if let Some(section) = self.show {
            match section {
                ConfigSection::Source => {
                    if self.default {
                        serde_json::to_string_pretty(&SourceConfiguration::from_workspace(CURRENT_DIR.clone()))?
                    } else {
                        serde_json::to_string_pretty(&configuration.source)?
                    }
                }
                ConfigSection::ExtensionHosts => {
                    if self.default {
                        serde_json::to_string_pretty(
                            &std::collections::BTreeMap::<String, ExtensionHostConfiguration>::new(),
                        )?
                    } else {
                        serde_json::to_string_pretty(&configuration.extension_hosts)?
                    }
                }
                ConfigSection::Linter => {
                    if self.default {
                        serde_json::to_string_pretty(&LinterConfiguration::default())?
                    } else {
                        serde_json::to_string_pretty(
                            &configuration.linter.to_filtered_value(configuration.php_version),
                        )?
                    }
                }
                ConfigSection::Formatter => {
                    if self.default {
                        serde_json::to_string_pretty(&FormatterConfiguration::default().to_value())?
                    } else {
                        serde_json::to_string_pretty(&configuration.formatter.to_value())?
                    }
                }
                ConfigSection::Twig => serde_json::to_string_pretty(&if self.default {
                    TwigConfiguration::default()
                } else {
                    configuration.twig.unwrap_or_default()
                })?,
                ConfigSection::TwigFormatter => serde_json::to_string_pretty(&if self.default {
                    TwigFormatterConfiguration::default()
                } else {
                    configuration.twig.and_then(|twig| twig.formatter).unwrap_or_default()
                })?,
                ConfigSection::TwigLinter => serde_json::to_string_pretty(&if self.default {
                    TwigLinterConfiguration::default()
                } else {
                    configuration.twig.and_then(|twig| twig.linter).unwrap_or_default()
                })?,
                ConfigSection::Analyzer => {
                    if self.default {
                        serde_json::to_string_pretty(&AnalyzerConfiguration::default())?
                    } else {
                        serde_json::to_string_pretty(&configuration.analyzer)?
                    }
                }
                ConfigSection::Parser => {
                    if self.default {
                        serde_json::to_string_pretty(&ParserConfiguration::default())?
                    } else {
                        serde_json::to_string_pretty(&configuration.parser)?
                    }
                }
                ConfigSection::Baseline => {
                    tracing::error!("Baseline is not a configuration section.");
                    tracing::error!("Use `--schema --show baseline` to get the baseline file schema.");

                    return Ok(ExitCode::FAILURE);
                }
            }
        } else if self.default {
            serde_json::to_string_pretty(&Configuration::from_workspace(CURRENT_DIR.clone()))?
        } else {
            // Filter rules based on configured integrations
            let filtered = configuration.to_filtered_value();
            serde_json::to_string_pretty(&filtered)?
        };

        println!("{}", json);

        Ok(ExitCode::SUCCESS)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    use mago_reporting::baseline::Baseline;
    use schemars::schema_for;

    use super::*;

    #[test]
    fn the_schemas_are_up_to_date() {
        let mut schemas = serde_json::json!({
            "configuration": schema_for!(Configuration),
            "source": schema_for!(SourceConfiguration),
            "extension-hosts": schema_for!(BTreeMap<String, ExtensionHostConfiguration>),
            "linter": schema_for!(LinterConfiguration),
            "formatter": schema_for!(FormatterConfiguration),
            "twig": schema_for!(TwigConfiguration),
            "twig.formatter": schema_for!(TwigFormatterConfiguration),
            "twig.linter": schema_for!(TwigLinterConfiguration),
            "analyzer": schema_for!(AnalyzerConfiguration),
            "parser": schema_for!(ParserConfiguration),
            "baseline": schema_for!(Baseline),
        });
        for section in ConfigSection::value_variants() {
            assert!(schemas[section.to_possible_value().unwrap().get_name()].is_object());
        }

        schemas["configuration"]["properties"]["threads"]["default"] = "@threads".into();
        let workspace = serde_json::to_string(&*CURRENT_DIR).unwrap();
        let schemas = serde_json::to_string_pretty(&schemas).unwrap().replace(&workspace, "\"@workspace\"") + "\n";

        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/config/schemas.json");
        if std::env::var_os("REGENERATE_SCHEMAS").is_some() {
            fs::write(&path, &schemas).unwrap();
        }

        let current = fs::read_to_string(&path).unwrap_or_default();
        assert!(current == schemas, "`src/config/schemas.json` is out of date: run `just regen-schemas`.");
    }
}
