use mago_codex::metadata::CodebaseMetadata;
use mago_names::ResolvedNames;
use mago_syntax::cst::Program;
use mago_syntax::walker::MutWalker;

use crate::context::GuardContext;
use crate::matcher::CompiledPatterns;
use crate::report::FortressReport;
use crate::settings::Settings;
use crate::walker::GuardWalker;

pub mod path;
pub mod report;
pub mod settings;

mod context;
mod matcher;
mod perimeter;
mod structural;
mod walker;

/// The symbols a guard check looks up besides the program it checks.
pub trait SymbolTable: std::fmt::Debug {
    /// Whether `name` is a built-in class-like, function, or constant.
    fn is_built_in(&self, name: &[u8]) -> bool;

    fn is_built_in_function(&self, name: &[u8]) -> bool {
        self.is_built_in(name)
    }

    fn is_built_in_constant(&self, name: &[u8]) -> bool {
        self.is_built_in(name)
    }

    /// Whether the class `name` is final, or `None` if the class is unknown.
    fn is_final_class(&self, name: &[u8]) -> Option<bool>;
}

impl SymbolTable for CodebaseMetadata {
    fn is_built_in(&self, name: &[u8]) -> bool {
        self.get_class_like(name)
            .map(|class_like| &class_like.flags)
            .or_else(|| self.get_function(name).map(|function| &function.flags))
            .or_else(|| self.get_constant(name).map(|constant| &constant.flags))
            .is_some_and(|flags| flags.is_built_in())
    }

    fn is_built_in_function(&self, name: &[u8]) -> bool {
        self.get_function(name).is_some_and(|function| function.flags.is_built_in())
    }

    fn is_built_in_constant(&self, name: &[u8]) -> bool {
        self.get_constant(name).is_some_and(|constant| constant.flags.is_built_in())
    }

    fn is_final_class(&self, name: &[u8]) -> Option<bool> {
        self.get_class(name).map(|class| class.flags.is_final())
    }
}

#[derive(Debug)]
pub struct ArchitecturalGuard {
    settings: Settings,
    patterns: CompiledPatterns,
}

impl ArchitecturalGuard {
    /// Creates a new Guard instance.
    ///
    /// # Arguments
    ///
    /// * `settings` - The guard settings containing architectural rules
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        let patterns = CompiledPatterns::compile(settings.patterns());

        Self { settings, patterns }
    }

    /// Performs architectural boundary checking on a program.
    ///
    /// # Arguments
    ///
    /// * `symbols` - The symbols the program refers to but does not declare
    /// * `program` - The CST of the program
    /// * `resolved_names` - The resolved names for the program
    ///
    /// # Returns
    ///
    /// A `FortressReport` with all violations found and skip status.
    #[must_use]
    pub fn check<'ast, 'arena>(
        &self,
        symbols: &dyn SymbolTable,
        program: &'ast Program<'arena>,
        resolved_names: &'ast ResolvedNames<'arena>,
    ) -> FortressReport {
        let mut context = GuardContext::new(resolved_names, &self.settings, &self.patterns, symbols);

        let perimeter = self.settings.should_run_perimeter();
        let structural = self.settings.should_run_structural();
        let mut walker = GuardWalker { perimeter: perimeter == Some(true), structural: structural == Some(true) };
        if walker.perimeter || walker.structural {
            walker.walk_program(program, &mut context);
        }

        let mut report = context.report();
        report.missing_perimeter_configuration = perimeter == Some(false);
        report.missing_structural_configuration = structural == Some(false);
        report
    }
}
