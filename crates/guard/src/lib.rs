use mago_codex::metadata::CodebaseMetadata;
use mago_names::ResolvedNames;
use mago_syntax::cst::Program;
use mago_syntax::walker::MutWalker;

use crate::context::GuardContext;
use crate::perimeter::DependenciesGuardWalker;
use crate::report::FortressReport;
use crate::settings::Settings;
use crate::structural::StructuralGuardWalker;

pub mod path;
pub mod report;
pub mod settings;

mod context;
mod matcher;
mod perimeter;
mod structural;

/// The symbols a guard check looks up besides the program it checks.
pub trait SymbolTable: std::fmt::Debug {
    /// Whether `name` is a built-in class-like, function, or constant.
    fn is_built_in(&self, name: &[u8]) -> bool;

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

    fn is_final_class(&self, name: &[u8]) -> Option<bool> {
        self.get_class(name).map(|class| class.flags.is_final())
    }
}

#[derive(Debug)]
pub struct ArchitecturalGuard {
    settings: Settings,
}

impl ArchitecturalGuard {
    /// Creates a new Guard instance.
    ///
    /// # Arguments
    ///
    /// * `settings` - The guard settings containing architectural rules
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        Self { settings }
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
        let mut context = GuardContext::new(resolved_names, &self.settings, symbols);

        let mut missing_perimeter_configuration = false;
        let mut missing_structural_configuration = false;

        // Run perimeter guard based on settings
        match self.settings.should_run_perimeter() {
            Some(true) => DependenciesGuardWalker.walk_program(program, &mut context),
            Some(false) => missing_perimeter_configuration = true,
            None => {
                // Mode doesn't allow perimeter
            }
        }

        // Run structural guard based on settings
        match self.settings.should_run_structural() {
            Some(true) => StructuralGuardWalker.walk_program(program, &mut context),
            Some(false) => missing_structural_configuration = true,
            None => {
                // Mode doesn't allow structural
            }
        }

        let mut report = context.report();
        report.missing_perimeter_configuration = missing_perimeter_configuration;
        report.missing_structural_configuration = missing_structural_configuration;
        report
    }
}
