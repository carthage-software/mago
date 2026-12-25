use std::sync::Arc;

use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_database::membership::PathExclusions;
use mago_guard::ArchitecturalGuard;
use mago_guard::SymbolTable;
use mago_names::ResolvedNames;
use mago_reporting::IssueCollection;
use mago_syntax::cst::Program;

/// What `mago guard` checks, for the files the server reports on.
#[derive(Debug)]
pub struct GuardContext {
    pub guard: ArchitecturalGuard,
    pub symbols: Arc<dyn SymbolTable + Send + Sync>,
    pub excludes: PathExclusions,
}

impl GuardContext {
    pub(crate) fn covers(&self, file: &File) -> bool {
        file.file_type.is_host() && !self.excludes.excludes_file(file)
    }

    /// Syntax errors are left to the analyzer and the linter.
    pub(crate) fn check<'arena>(
        &self,
        arena: &'arena LocalArena,
        file: &File,
        program: &Program<'arena>,
        names: &ResolvedNames<'arena>,
    ) -> IssueCollection {
        self.guard.check(self.symbols.as_ref(), program, names).report_into_issues(arena, file, program)
    }
}
