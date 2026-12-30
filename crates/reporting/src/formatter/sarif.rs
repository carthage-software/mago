use std::io::Write;

use serde::Serialize;

use mago_database::DatabaseReader;
use mago_database::ReadDatabase;
use mago_database::file::HasFileId;

use crate::Annotation;
use crate::Issue;
use crate::IssueCollection;
use crate::Level;
use crate::error::ReportingError;
use crate::formatter::Formatter;
use crate::formatter::FormatterConfig;

#[derive(Serialize)]
struct Sarif<'issue> {
    runs: [Run<'issue>; 1],
    version: &'static str,
}

#[derive(Serialize)]
struct Run<'issue> {
    results: Vec<SarifResult<'issue>>,
    tool: Tool,
}

#[derive(Serialize)]
struct Tool {
    driver: ToolComponent,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolComponent {
    information_uri: &'static str,
    name: &'static str,
    version: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifResult<'issue> {
    level: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    locations: Vec<Location<'issue>>,
    message: Message<'issue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rule_id: Option<&'issue str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Location<'issue> {
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<Message<'issue>>,
    physical_location: PhysicalLocation,
}

#[derive(Serialize)]
struct Message<'issue> {
    #[serde(skip_serializing_if = "Option::is_none")]
    markdown: Option<String>,
    text: &'issue str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhysicalLocation {
    artifact_location: ArtifactLocation,
    region: Region,
}

#[derive(Serialize)]
struct ArtifactLocation {
    uri: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    end_column: u32,
    end_line: u32,
    start_column: u32,
    start_line: u32,
}

/// Formatter that outputs issues in SARIF (Static Analysis Results Interchange Format) 2.1.0.
///
/// SARIF is an OASIS standard for representing static analysis tool output, enabling
/// integration with GitHub Code Scanning, GitLab Code Quality, and other CI/CD platforms.
pub(crate) struct SarifFormatter;

impl Formatter for SarifFormatter {
    fn format(
        &self,
        writer: &mut dyn Write,
        issues: &IssueCollection,
        database: &ReadDatabase,
        config: &FormatterConfig,
    ) -> Result<(), ReportingError> {
        let sarif_log = build_sarif_log(issues, config, database)?;
        crate::formatter::utils::write_pretty_json(writer, &sarif_log)?;

        Ok(())
    }
}

fn build_sarif_log<'issue>(
    issues: &'issue IssueCollection,
    config: &FormatterConfig,
    database: &ReadDatabase,
) -> Result<Sarif<'issue>, ReportingError> {
    let results = crate::formatter::utils::filter_issues(issues, config, false)
        .map(|issue| convert_issue_to_result(issue, database))
        .collect::<Result<_, _>>()?;
    let driver = ToolComponent {
        information_uri: "https://github.com/carthage-software/mago",
        name: "mago",
        version: env!("CARGO_PKG_VERSION"),
    };

    Ok(Sarif { runs: [Run { results, tool: Tool { driver } }], version: "2.1.0" })
}

fn convert_issue_to_result<'issue>(
    issue: &'issue Issue,
    database: &ReadDatabase,
) -> Result<SarifResult<'issue>, ReportingError> {
    let markdown = (!issue.notes.is_empty() || issue.help.is_some()).then(|| {
        let mut markdown = issue.message.to_string();

        if !issue.notes.is_empty() {
            markdown.push_str("\n\n**Notes:**\n");
            for note in &issue.notes {
                markdown.push_str("- ");
                markdown.push_str(note);
                markdown.push('\n');
            }
        }

        if let Some(help) = &issue.help {
            markdown.push_str("\n**Help:** ");
            markdown.push_str(help);
        }

        markdown
    });

    let mut locations = Vec::new();
    for annotation in &issue.annotations {
        let location = annotation_to_location(annotation, database)?;
        if annotation.is_primary() {
            locations.insert(0, location);
        } else {
            locations.push(location);
        }
    }

    Ok(SarifResult {
        level: level_to_sarif(issue.level),
        locations,
        message: Message { markdown, text: &issue.message },
        rule_id: issue.code.as_deref(),
    })
}

fn annotation_to_location<'issue>(
    annotation: &'issue Annotation,
    database: &ReadDatabase,
) -> Result<Location<'issue>, ReportingError> {
    let file = database.get(&annotation.span.file_id())?;
    let uri = match &file.path {
        Some(path) => path.to_string_lossy().into_owned(),
        None => String::from_utf8_lossy(&file.name).into_owned(),
    };

    Ok(Location {
        message: annotation.message.as_deref().map(|text| Message { markdown: None, text }),
        physical_location: PhysicalLocation {
            artifact_location: ArtifactLocation { uri },
            region: Region {
                end_column: file.column_number(annotation.span.end.offset) + 1,
                end_line: file.line_number(annotation.span.end.offset) + 1,
                start_column: file.column_number(annotation.span.start.offset) + 1,
                start_line: file.line_number(annotation.span.start.offset) + 1,
            },
        },
    })
}

fn level_to_sarif(level: Level) -> &'static str {
    match level {
        Level::Error => "error",
        Level::Warning => "warning",
        Level::Help | Level::Note => "note",
    }
}
