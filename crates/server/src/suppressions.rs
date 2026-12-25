use mago_database::Database;
use mago_database::DatabaseReader;
use mago_reporting::CompiledIgnoreSet;
use mago_reporting::Issue;
use mago_reporting::baseline::Baseline;
use mago_reporting::baseline::BaselineMatcher;

/// The issues that the configuration hides, as it does on the command line.
#[derive(Debug, Default)]
pub struct Suppressions {
    pub analyzer_ignores: CompiledIgnoreSet,
    pub analyzer_baseline: Option<Baseline>,
    pub linter_baseline: Option<Baseline>,
    pub guard_baseline: Option<Baseline>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Tool {
    Analyzer,
    Linter,
    Guard,
}

/// The baselines for one pass over the issues of some files.
pub(crate) struct Baselines<'baseline> {
    analyzer: Option<BaselineMatcher<'baseline>>,
    linter: Option<BaselineMatcher<'baseline>>,
    guard: Option<BaselineMatcher<'baseline>>,
}

impl Suppressions {
    pub(crate) fn ignores(&self, issue: &Issue, database: &Database<'_>) -> bool {
        self.analyzer_ignores.is_ignored(issue, |file| {
            database.get_ref(&file).ok().map(|file| String::from_utf8_lossy(&file.name).into_owned())
        })
    }

    pub(crate) fn baselines(&self) -> Baselines<'_> {
        Baselines {
            analyzer: self.analyzer_baseline.as_ref().map(Baseline::matcher),
            linter: self.linter_baseline.as_ref().map(Baseline::matcher),
            guard: self.guard_baseline.as_ref().map(Baseline::matcher),
        }
    }
}

impl Baselines<'_> {
    pub(crate) fn list(&self, tool: Tool, issue: &Issue, database: &Database<'_>) -> bool {
        let baseline = match tool {
            Tool::Analyzer => &self.analyzer,
            Tool::Linter => &self.linter,
            Tool::Guard => &self.guard,
        };
        baseline.as_ref().is_some_and(|baseline| baseline.matches(issue, database))
    }
}
