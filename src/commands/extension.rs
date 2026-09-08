//! Inspect and validate configured external extension hosts.

use std::fmt::Write as _;
use std::process::ExitCode;

use clap::Parser;
use clap::Subcommand;

use mago_analyzer::external::ExternalPlugin;
use mago_linter::external::ExternalRule;

use crate::config::Configuration;
use crate::config::extension::ExtensionHostConfiguration;
use crate::error::Error;
use crate::extensions::initialize_external_extensions;
use crate::extensions::warn_about_unregistered_rules;

/// Manage external extensions configured for this workspace.
#[derive(Parser, Debug)]
#[command(name = "extension", about = "Inspect and validate external extensions.")]
pub struct ExtensionCommand {
    #[command(subcommand)]
    command: ExtensionSubcommand,
}

#[derive(Subcommand, Debug)]
enum ExtensionSubcommand {
    /// List configured extensions, the linter rules and the analyzer plugins they expose.
    List {
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Start every configured host and validate its registration.
    Validate,
}

/// One extension, with its linter rules and analyzer plugins joined by identifier.
#[derive(Debug)]
struct ListedExtension<'registration> {
    identifier: &'registration str,
    name: &'registration str,
    version: &'registration str,
    rules: &'registration [ExternalRule],
    plugins: &'registration [ExternalPlugin],
}

impl ExtensionCommand {
    pub fn execute(self, configuration: Configuration) -> Result<ExitCode, Error> {
        let mago_threads = configuration.threads;
        let enabled_hosts = configuration.extension_hosts.iter().filter(|(_, host)| host.enabled).collect::<Vec<_>>();
        let enabled_plugins = &configuration.analyzer.plugins;
        let disable_defaults = configuration.analyzer.disable_default_plugins;
        // `list` only reads the registrations, so it initializes no plugin.
        let (initialized_plugins, skip_default_plugins) = match self.command {
            ExtensionSubcommand::List { .. } => (&[][..], true),
            ExtensionSubcommand::Validate => (enabled_plugins.as_slice(), disable_defaults),
        };
        let external = initialize_external_extensions(
            &configuration.extension_hosts,
            configuration.php_version,
            configuration.analyzer.strict_arithmetic,
            mago_threads,
            initialized_plugins,
            skip_default_plugins,
        )?;

        warn_about_unregistered_rules(&configuration.linter.rules, external.as_ref().map(|(linter, _)| linter));

        let listed =
            external.as_ref().map(|(linter, analyzer)| join_registrations(linter.extensions(), analyzer.extensions()));
        match self.command {
            ExtensionSubcommand::List { json } => {
                let listed = listed.unwrap_or_default();
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&list_json(
                            &enabled_hosts,
                            mago_threads,
                            &listed,
                            enabled_plugins,
                            disable_defaults,
                        ))?
                    );
                } else if external.is_none() {
                    println!("No external extensions are configured.");
                } else {
                    print!("{}", render_list(&enabled_hosts, mago_threads, &listed, enabled_plugins, disable_defaults));
                }
            }
            ExtensionSubcommand::Validate => {
                if let Some(listed) = listed {
                    let rules = listed.iter().map(|extension| extension.rules.len()).sum::<usize>();
                    let plugins = listed.iter().map(|extension| extension.plugins.len()).sum::<usize>();
                    println!(
                        "Validated {} extension(s) from {} host(s): {rules} linter rule(s), {plugins} analyzer plugin(s).",
                        listed.len(),
                        enabled_hosts.len(),
                    );
                } else {
                    println!("No external extensions are configured.");
                }
            }
        }

        Ok(ExitCode::SUCCESS)
    }
}

/// Joins the linter and analyzer registrations by extension identifier, in registration order.
fn join_registrations<'registration>(
    linter: &'registration [mago_linter::external::ExternalExtension],
    analyzer: &'registration [mago_analyzer::external::ExternalExtension],
) -> Vec<ListedExtension<'registration>> {
    let mut listed = linter
        .iter()
        .map(|extension| ListedExtension {
            identifier: &extension.identifier,
            name: &extension.name,
            version: &extension.version,
            rules: &extension.rules,
            plugins: &[],
        })
        .collect::<Vec<_>>();

    for extension in analyzer {
        if let Some(entry) = listed.iter_mut().find(|entry| entry.identifier == extension.identifier) {
            entry.plugins = &extension.plugins;
        } else {
            listed.push(ListedExtension {
                identifier: &extension.identifier,
                name: &extension.name,
                version: &extension.version,
                rules: &[],
                plugins: &extension.plugins,
            });
        }
    }

    listed
}

fn render_list(
    enabled_hosts: &[(&String, &ExtensionHostConfiguration)],
    mago_threads: usize,
    listed: &[ListedExtension<'_>],
    enabled_plugins: &[String],
    disable_defaults: bool,
) -> String {
    let mut output = String::new();
    output.push_str("Extension hosts:\n");
    for (host, host_configuration) in enabled_hosts {
        let workers = host_configuration.worker_count(mago_threads);
        if host_configuration.workers == 0 {
            let _ = writeln!(output, "  {host} (adaptive, up to {workers} workers)");
        } else {
            let _ = writeln!(output, "  {host} ({workers} workers)");
        }
    }

    output.push_str("Registered extensions:\n");
    for extension in listed {
        let _ = writeln!(output, "{} ({})", extension.name, extension.identifier);
        let _ = writeln!(output, "  Version: {}", extension.version);
        let _ = writeln!(output, "  Linter rules: {}", extension.rules.len());
        for rule in extension.rules {
            let _ = writeln!(output, "    {} ({})", rule.code, rule.default_level);
        }

        let _ = writeln!(output, "  Analyzer plugins: {}", extension.plugins.len());
        for plugin in extension.plugins {
            let state = if plugin.is_enabled_by(enabled_plugins, disable_defaults) { "enabled" } else { "disabled" };
            let _ = write!(output, "    {} ({state})", plugin.identifier);
            if !plugin.capabilities.is_empty() {
                let _ = write!(output, ": {}", plugin.capabilities.join(", "));
            }

            output.push('\n');
        }
    }

    output
}

fn list_json(
    enabled_hosts: &[(&String, &ExtensionHostConfiguration)],
    mago_threads: usize,
    listed: &[ListedExtension<'_>],
    enabled_plugins: &[String],
    disable_defaults: bool,
) -> serde_json::Value {
    let hosts = enabled_hosts
        .iter()
        .map(|(host, host_configuration)| {
            serde_json::json!({
                "host": host,
                "adaptive": host_configuration.workers == 0,
                "workers": host_configuration.worker_count(mago_threads).get(),
            })
        })
        .collect::<Vec<_>>();

    let extensions = listed
        .iter()
        .map(|extension| {
            serde_json::json!({
                "identifier": extension.identifier,
                "name": extension.name,
                "version": extension.version,
                "linter-rules": extension.rules.iter().map(|rule| serde_json::json!({
                    "code": rule.code,
                    "name": rule.name,
                    "description": rule.description,
                    "default-level": rule.default_level,
                    "default-enabled": rule.default_enabled,
                    "targets": rule.targets.iter().map(ToString::to_string).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "analyzer-plugins": extension.plugins.iter().map(|plugin| serde_json::json!({
                    "identifier": plugin.identifier,
                    "name": plugin.name,
                    "description": plugin.description,
                    "aliases": plugin.aliases,
                    "default-enabled": plugin.default_enabled,
                    "enabled": plugin.is_enabled_by(enabled_plugins, disable_defaults),
                    "capabilities": plugin.capabilities,
                })).collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>();

    serde_json::json!({ "hosts": hosts, "extensions": extensions })
}

#[cfg(test)]
mod tests {
    use mago_reporting::Level;
    use mago_syntax::cst::NodeKind;

    use super::*;

    fn plugin(identifier: &str, default_enabled: bool, capabilities: &[&'static str]) -> ExternalPlugin {
        ExternalPlugin {
            index: 0,
            extension: "acme/conventions".to_owned(),
            identifier: identifier.to_owned(),
            name: identifier.to_owned(),
            description: "A plugin.".to_owned(),
            aliases: vec!["short".to_owned()],
            default_enabled,
            initialization: false,
            before_analysis: false,
            after_file_analysis: false,
            after_file_expression_types: false,
            node_analysis: false,
            after_analysis: false,
            capabilities: capabilities.to_vec(),
        }
    }

    fn linter_extension(identifier: &str, rules: &[&str]) -> mago_linter::external::ExternalExtension {
        mago_linter::external::ExternalExtension {
            identifier: identifier.to_owned(),
            name: "Conventions".to_owned(),
            version: "1.2.0".to_owned(),
            rules: rules
                .iter()
                .map(|code| ExternalRule {
                    code: (*code).to_owned(),
                    name: (*code).to_owned(),
                    description: "A rule.".to_owned(),
                    default_level: Level::Error,
                    default_enabled: true,
                    targets: vec![NodeKind::Class],
                })
                .collect(),
        }
    }

    fn analyzer_extension(
        identifier: &str,
        plugins: Vec<ExternalPlugin>,
    ) -> mago_analyzer::external::ExternalExtension {
        mago_analyzer::external::ExternalExtension {
            identifier: identifier.to_owned(),
            name: "Conventions".to_owned(),
            version: "1.2.0".to_owned(),
            plugins,
        }
    }

    #[test]
    fn joins_rules_and_plugins_of_one_extension_in_registration_order() {
        let linter = vec![linter_extension("zeta/rules", &["zeta/one"]), linter_extension("acme/conventions", &[])];
        let analyzer = vec![
            analyzer_extension("zeta/rules", Vec::new()),
            analyzer_extension("acme/conventions", vec![plugin("acme/doctrine", true, &[])]),
        ];

        let listed = join_registrations(&linter, &analyzer);

        assert_eq!(
            listed.iter().map(|extension| extension.identifier).collect::<Vec<_>>(),
            ["zeta/rules", "acme/conventions"]
        );
        assert_eq!(listed[0].rules.len(), 1);
        assert!(listed[0].plugins.is_empty());
        assert!(listed[1].rules.is_empty());
        assert_eq!(listed[1].plugins.len(), 1);
    }

    #[test]
    fn keeps_an_extension_only_the_analyzer_registered() {
        let analyzer = vec![analyzer_extension("acme/conventions", vec![plugin("acme/doctrine", true, &[])])];

        let listed = join_registrations(&[], &analyzer);

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].plugins.len(), 1);
    }

    #[test]
    fn renders_plugins_with_their_state_and_capabilities() {
        let linter = vec![linter_extension("acme/conventions", &["acme/prefer-interpolation"])];
        let analyzer = vec![analyzer_extension(
            "acme/conventions",
            vec![
                plugin("acme/doctrine", true, &["method-return-type-provider", "after-analysis-hook"]),
                plugin("acme/symfony-security", false, &["node-analysis-hook"]),
                plugin("acme/empty", true, &[]),
            ],
        )];
        let listed = join_registrations(&linter, &analyzer);

        let output = render_list(&[], 4, &listed, &[], false);

        assert!(output.contains("  Linter rules: 1\n    acme/prefer-interpolation (error)\n"), "{output}");
        assert!(output.contains("  Analyzer plugins: 3\n"), "{output}");
        assert!(
            output.contains("    acme/doctrine (enabled): method-return-type-provider, after-analysis-hook\n"),
            "{output}"
        );
        assert!(output.contains("    acme/symfony-security (disabled): node-analysis-hook\n"), "{output}");
        assert!(output.contains("    acme/empty (enabled)\n"), "{output}");
    }

    #[test]
    fn a_plugin_selected_by_alias_is_reported_as_enabled() {
        let analyzer = vec![analyzer_extension(
            "acme/conventions",
            vec![plugin("acme/symfony-security", false, &["node-analysis-hook"])],
        )];
        let listed = join_registrations(&[], &analyzer);
        let selected = vec!["SHORT".to_owned()];

        let json = list_json(&[], 4, &listed, &selected, false);
        let plugin = &json["extensions"][0]["analyzer-plugins"][0];

        assert_eq!(plugin["enabled"], serde_json::json!(true));
        assert_eq!(plugin["default-enabled"], serde_json::json!(false));
        assert_eq!(plugin["aliases"], serde_json::json!(["short"]));
        assert_eq!(plugin["capabilities"], serde_json::json!(["node-analysis-hook"]));
    }

    #[test]
    fn disabling_defaults_turns_a_default_plugin_off() {
        let analyzer = vec![analyzer_extension("acme/conventions", vec![plugin("acme/doctrine", true, &[])])];
        let listed = join_registrations(&[], &analyzer);

        let json = list_json(&[], 4, &listed, &[], true);
        assert_eq!(json["extensions"][0]["analyzer-plugins"][0]["enabled"], serde_json::json!(false));
    }

    #[test]
    fn lists_no_extension_as_empty_json() {
        assert_eq!(list_json(&[], 4, &[], &[], false), serde_json::json!({ "hosts": [], "extensions": [] }));
    }
}
