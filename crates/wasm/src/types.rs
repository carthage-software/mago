use serde::Deserialize;
use serde::Serialize;

use mago_database::file::File;
use mago_reporting::AnnotationKind;
use mago_reporting::Issue;
use mago_reporting::Level;

/// The source tool that reported the issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueSource {
    Linter,
    Analyzer,
    Both,
}

/// WASM-safe issue representation that uses line/column positions instead of byte offsets.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmIssue {
    /// The source tool that reported the issue.
    pub source: IssueSource,
    /// The severity level: "error", "warning", "note", or "help".
    pub level: String,
    /// An optional code identifying the issue type (e.g., "lint:redundant-final-method-modifier").
    pub code: Option<String>,
    /// The main message describing the issue.
    pub message: String,
    /// Additional notes related to the issue.
    pub notes: Vec<String>,
    /// An optional help message suggesting possible solutions.
    pub help: Option<String>,
    /// An optional link to external resources for more information.
    pub link: Option<String>,
    /// Annotations highlighting specific code locations.
    pub annotations: Vec<WasmAnnotation>,
}

/// WASM-safe annotation with line/column positions instead of byte offsets.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmAnnotation {
    /// An optional message associated with the annotation.
    pub message: Option<String>,
    /// The kind of annotation: "primary" or "secondary".
    pub kind: String,
    /// The starting line number (1-based).
    pub start_line: u32,
    /// The starting column number (1-based).
    pub start_column: u32,
    /// The ending line number (1-based).
    pub end_line: u32,
    /// The ending column number (1-based).
    pub end_column: u32,
}

impl WasmIssue {
    /// Converts an `Issue` to a `WasmIssue`, resolving byte offsets to line/column positions.
    ///
    /// # Arguments
    ///
    /// * `issue` - The issue to convert.
    /// * `file` - The file containing the issue, used to resolve positions.
    /// * `source` - The source tool that reported the issue.
    pub fn from_issue(issue: &Issue, file: &File, source: IssueSource) -> Self {
        let annotations = issue
            .annotations
            .iter()
            .map(|ann| {
                let start_offset = ann.span.start.offset;
                let end_offset = ann.span.end.offset;

                let start_line = file.line_number(start_offset) + 1;
                let start_column = file.column_number(start_offset) + 1;
                let end_line = file.line_number(end_offset) + 1;
                let end_column = file.column_number(end_offset) + 1;

                WasmAnnotation {
                    message: ann.message.as_deref().map(str::to_owned),
                    kind: match ann.kind {
                        AnnotationKind::Primary => "primary".to_string(),
                        AnnotationKind::Secondary => "secondary".to_string(),
                    },
                    start_line,
                    start_column,
                    end_line,
                    end_column,
                }
            })
            .collect();

        WasmIssue {
            source,
            level: match issue.level {
                Level::Error => "error".to_string(),
                Level::Warning => "warning".to_string(),
                Level::Note => "note".to_string(),
                Level::Help => "help".to_string(),
            },
            code: issue.code.clone(),
            message: issue.message.to_string(),
            notes: issue.notes.iter().map(ToString::to_string).collect(),
            help: issue.help.as_deref().map(str::to_owned),
            link: issue.link.clone(),
            annotations,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmRuleInfo {
    pub code: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub default_enabled: bool,
    pub requires_integration: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmIntegrationInfo {
    pub id: String,
    pub name: String,
}

/// WASM-safe plugin info for exposing available plugins to the frontend.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmPluginInfo {
    /// Canonical plugin identifier (e.g., "stdlib").
    pub id: String,
    /// Human-readable name (e.g., "PHP Standard Library").
    pub name: String,
    /// Description of what the plugin provides.
    pub description: String,
    /// Alternative names that resolve to this plugin.
    pub aliases: Vec<String>,
    /// Whether this plugin is enabled by default.
    pub default_enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WasmAnalyzerSettings {
    pub find_unused_expressions: bool,
    pub find_unused_definitions: bool,
    pub find_overly_wide_return_types: bool,
    pub find_overly_wide_throw_types: bool,
    pub analyze_dead_code: bool,
    pub memoize_properties: bool,
    pub allow_possibly_undefined_array_keys: bool,
    pub check_throws: bool,
    pub check_dead_catch: bool,
    pub check_throw_type_covariance: bool,
    pub strict_arithmetic: bool,
    pub unchecked_exceptions: Vec<String>,
    pub unchecked_exception_classes: Vec<String>,
    pub check_missing_override: bool,
    pub find_unused_parameters: bool,
    pub strict_list_index_checks: bool,
    pub strict_array_index_existence: bool,
    pub allow_array_truthy_operand: bool,
    pub allow_operator_overloading: bool,
    pub no_boolean_literal_comparison: bool,
    pub enforce_class_finality: bool,
    pub check_missing_type_hints: bool,
    pub check_closure_missing_type_hints: bool,
    pub check_arrow_function_missing_type_hints: bool,
    pub allow_implicit_pipe_callable_types: bool,
    pub register_super_globals: bool,
    pub trust_existence_checks: bool,
    pub class_initializers: Vec<String>,
    pub check_property_initialization: bool,
    pub check_use_statements: bool,
    pub check_experimental: bool,
    pub check_name_casing: bool,
    pub require_api_or_internal: bool,
    pub allow_side_effects_in_conditions: bool,
    /// Disable all default plugins (including stdlib).
    pub disable_default_plugins: bool,
    /// List of plugins to enable (by name or alias).
    pub plugins: Vec<String>,
}

impl Default for WasmAnalyzerSettings {
    fn default() -> Self {
        Self {
            find_unused_expressions: true,
            find_unused_definitions: true,
            find_overly_wide_return_types: false,
            find_overly_wide_throw_types: false,
            analyze_dead_code: false,
            memoize_properties: false,
            allow_possibly_undefined_array_keys: false,
            check_throws: false,
            check_dead_catch: false,
            check_throw_type_covariance: false,
            strict_arithmetic: false,
            unchecked_exceptions: Vec::new(),
            unchecked_exception_classes: Vec::new(),
            check_missing_override: false,
            find_unused_parameters: false,
            strict_list_index_checks: false,
            strict_array_index_existence: false,
            allow_array_truthy_operand: false,
            allow_operator_overloading: false,
            no_boolean_literal_comparison: false,
            enforce_class_finality: false,
            check_missing_type_hints: false,
            check_closure_missing_type_hints: false,
            check_arrow_function_missing_type_hints: false,
            allow_implicit_pipe_callable_types: false,
            register_super_globals: true,
            trust_existence_checks: true,
            class_initializers: Vec::new(),
            check_property_initialization: false,
            check_use_statements: false,
            check_experimental: false,
            check_name_casing: false,
            require_api_or_internal: false,
            allow_side_effects_in_conditions: true,
            disable_default_plugins: false,
            plugins: Vec::new(),
        }
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WasmLinterSettings {
    pub disabled_rules: Vec<String>,
    pub integrations: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WasmSettings {
    pub php_version: String,
    pub analyzer: WasmAnalyzerSettings,
    pub linter: WasmLinterSettings,
}
