use mago_names::ResolvedNames;
use mago_span::HasPosition;

use crate::SymbolTable;
use crate::matcher::CompiledPatterns;
use crate::report::FortressReport;
use crate::report::breach::BoundaryBreach;
use crate::report::flaw::StructuralFlaw;
use crate::settings::Settings;

/// Context for guard operations, providing access to resolved names and issue collection.
#[derive(Debug)]
pub struct GuardContext<'ctx, 'arena> {
    pub resolved_names: &'ctx ResolvedNames<'arena>,
    pub settings: &'ctx Settings,
    pub patterns: &'ctx CompiledPatterns,
    pub symbols: &'ctx dyn SymbolTable,
    pub boundary_breaches: Vec<BoundaryBreach>,
    pub structural_flaws: Vec<StructuralFlaw>,
    pub current_namespace: Option<&'arena [u8]>,
}

impl<'ctx, 'arena> GuardContext<'ctx, 'arena> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        resolved_names: &'ctx ResolvedNames<'arena>,
        settings: &'ctx Settings,
        patterns: &'ctx CompiledPatterns,
        symbols: &'ctx dyn SymbolTable,
    ) -> Self {
        Self {
            resolved_names,
            settings,
            patterns,
            symbols,
            boundary_breaches: vec![],
            structural_flaws: vec![],
            current_namespace: None,
        }
    }

    /// Sets the current namespace in the context.
    pub fn set_current_namespace(&mut self, namespace: Option<&'arena [u8]>) {
        self.current_namespace = namespace;
    }

    /// Gets the current namespace from the context, or an empty string if none is set.
    pub fn get_current_namespace(&self) -> &'arena [u8] {
        self.current_namespace.unwrap_or(b"")
    }

    /// Retrieves the fully qualified name associated with a given position in the code.
    ///
    /// # Panics
    ///
    /// Panics if no name is found at the specified position.
    pub fn lookup_name(&self, position: &impl HasPosition) -> &'arena [u8] {
        self.resolved_names.get(&position.position())
    }

    /// Attempts to retrieve the fully qualified name associated with a given position.
    ///
    /// Returns `None` if no name is found at the specified position.
    pub fn try_lookup_name(&self, position: &impl HasPosition) -> Option<&'arena [u8]> {
        self.resolved_names.resolve(position)
    }

    /// Consumes the context and generates a `FortressReport` containing all collected issues.
    pub fn report(self) -> FortressReport {
        FortressReport {
            boundary_breaches: self.boundary_breaches,
            structural_flaws: self.structural_flaws,
            missing_perimeter_configuration: false,
            missing_structural_configuration: false,
        }
    }
}
