use mago_allocator::Arena;
use std::cell::RefCell;
use std::rc::Rc;

use foldhash::HashSet;

use mago_algebra::assertion_set::AssertionSet;
use mago_algebra::clause::Clause;
use mago_codex::assertion::Assertion;
use mago_codex::context::ScopeContext;
use mago_codex::ttype::TType;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::combine_union_types_rc;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::union::TUnion;
use mago_span::Span;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::word;

use crate::common::global::get_global_variable_type;
use crate::common::global::get_super_globals;
use crate::context::Context;
use crate::context::block_flags::BlockContextFlags;
use crate::context::scope::control_action::ControlActionSet;
use crate::context::scope::finally_scope::FinallyScope;
use crate::context::scope::var_has_root;
use crate::reconciler::assertion_reconciler;
use crate::reconciler::negated_assertion_reconciler;
use crate::utils::expression::uses_variable_as_offset;
use mago_bytes::BytesDisplay;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BreakContext {
    Switch(Span),
    Loop(Span),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceConstraintSource {
    Global,
    Static,
    Parameter,
    Argument,
    Property,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceConstraint {
    pub constraint_span: Span,
    pub source: ReferenceConstraintSource,
    pub constraint_type: Option<Rc<TUnion>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PossiblyThrownGenericException {
    pub atomic_type: TAtomic,
    pub span: Span,
    pub object_names: Vec<Word>,
}

#[derive(Clone, Debug)]
pub struct BlockContext<'ctx> {
    pub scope: ScopeContext<'ctx>,
    pub locals: WordMap<Rc<TUnion>>,
    pub static_locals: WordSet,
    pub variables_possibly_in_scope: WordSet,
    pub conditionally_referenced_variable_ids: WordSet,
    pub assigned_variable_ids: WordMap<u32>,
    pub possibly_assigned_variable_ids: WordSet,
    pub derived_local_sources: WordMap<Word>,
    pub foreach_variables: WordSet,
    pub closure_captured_variables: WordSet,
    pub closure_writes_static_properties: bool,
    pub pipe: Option<(Span, Span)>,

    /// Maps a variable holding the result of `get_class($source)` to `$source`, so that
    /// `get_class()` case narrowing on the holder propagates back to the tested variable.
    pub class_string_sources: WordMap<Word>,
    /// Maps a variable to the variable or property it was assigned from while the value was an object,
    /// so that a call on one also forgets what is known about the properties of the other.
    pub object_alias_sources: WordMap<Word>,
    pub possibly_undefined_variable_ids: WordSet,

    /// Maps variable names to the number of times they have been referenced in the current scope.
    ///
    /// This might not contain all variables in `locals`, as it is only updated when a variable is referenced.
    pub referenced_counts: WordMap<u32>,

    /// Maps variable names to the local variable that they reference.
    ///
    /// All keys and values in this map are guaranteed to be set in `locals`.
    pub references_in_scope: WordMap<Word>,

    /// Maps a reference that branches leave bound differently to the variables it may refer to.
    pub uncertain_references: WordMap<WordSet>,

    /// Set of references to variables in another scope. These references will be marked as used if they are assigned to.
    pub references_to_external_scope: WordSet,

    /// A set of references that might still be in scope from a scope likely to cause confusion. This applies
    /// to references set inside a loop or if statement, since it's easy to forget about PHP's weird scope
    /// rules, and assigning to a reference will change the referenced variable rather than shadowing it.
    pub references_possibly_from_confusing_scope: WordSet,

    /// A map of variable names to their reference constraints,
    /// where the key is the variable name and the value is the reference constraint.
    pub by_reference_constraints: WordMap<ReferenceConstraint>,

    /// Bitflags for various context states (inside_conditional, inside_isset, etc.)
    pub flags: BlockContextFlags,

    pub clauses: Vec<Rc<Clause>>,
    pub reconciled_expression_clauses: Vec<Rc<Clause>>,
    pub known_functions: WordSet,
    pub known_constants: WordSet,
    pub break_types: Vec<BreakContext>,
    pub finally_scope: Option<Rc<RefCell<FinallyScope>>>,
    pub catch_scope: Option<Rc<RefCell<FinallyScope>>>,
    pub forget_logs: Vec<Rc<RefCell<WordSet>>>,
    pub parent_conflicting_clause_variables: WordSet,
    pub loop_bounds: (u32, u32),
    pub if_body_context: Option<Rc<RefCell<Self>>>,
    pub logical_and_true_context: Option<Rc<RefCell<Option<Self>>>>,
    pub logical_or_false_context: Option<Rc<RefCell<Option<Self>>>>,
    pub control_actions: ControlActionSet,
    pub possibly_thrown_exceptions: WordMap<HashSet<Span>>,
    pub possibly_thrown_generic_exceptions: HashSet<PossiblyThrownGenericException>,
    pub possibly_thrown_exceptions_for_too_wide: WordMap<HashSet<Span>>,
    pub possibly_thrown_generic_exceptions_for_too_wide: HashSet<PossiblyThrownGenericException>,

    /// Properties that are DEFINITELY initialized in ALL code paths.
    /// Uses intersection semantics - a property must be initialized in ALL branches.
    pub definitely_initialized_properties: WordSet,

    /// Properties that are POSSIBLY initialized (in at least one path).
    /// Uses union semantics - a property initialized in ANY branch is included.
    pub possibly_initialized_properties: WordSet,

    /// Property expression IDs proven uninitialized by the active control-flow path.
    ///
    /// This is populated by negated `isset()` assertions and consumed by readonly
    /// initialization checks. The declared property type is still consulted so that
    /// nullable properties are not treated as definitely uninitialized.
    pub definitely_uninitialized_property_ids: WordSet,

    /// Property expression IDs stored by a read inside `isset()` or `empty()` whose object could be `null`.
    pub unchecked_property_ids: WordSet,

    /// Methods called on $this that are DEFINITELY called in ALL code paths.
    /// Uses intersection semantics for tracking transitive initialization.
    pub definitely_called_methods: HashSet<Word>,

    /// Methods called on $this in at least one path.
    /// Uses union semantics.
    pub called_methods: HashSet<Word>,

    /// If this method calls `parent::`<method>() where <method> is a class initializer,
    /// this holds the initializer method name.
    pub calls_parent_initializer: Option<Word>,

    /// Active method call assertions from guard methods.
    /// When inside a conditional like `if ($obj->isValid())`, this tracks assertions
    /// about method return types that should be applied.
    ///
    /// Key: method call expression id (e.g., "$statements->first()")
    /// Value: assertion set to apply to the method's return type
    pub active_method_call_assertions: WordMap<AssertionSet>,

    class_type_relations: WordMap<WordSet>,
}

impl BreakContext {
    #[inline]
    pub const fn is_switch(&self) -> bool {
        matches!(self, BreakContext::Switch(_))
    }

    #[inline]
    pub const fn span(&self) -> Span {
        match self {
            BreakContext::Switch(span) | BreakContext::Loop(span) => *span,
        }
    }
}

impl ReferenceConstraint {
    pub fn new(constraint_span: Span, source: ReferenceConstraintSource, constraint_type: Option<Rc<TUnion>>) -> Self {
        let constraint_type = constraint_type.map(|mut constraint_type| {
            Rc::make_mut(&mut constraint_type).widen_literals();

            constraint_type
        });

        Self { constraint_span, source, constraint_type }
    }
}

/// Locate the first accessor separator (`->` or `[`) in `var_name`. Returns
/// the byte offset of the separator, or `None` if the name is a plain `$ident`.
///
/// A single linear scan with very favorable branch prediction.
#[inline]
pub(crate) fn find_accessor_separator(bytes: &[u8]) -> Option<usize> {
    let mut i = 0;
    let len = bytes.len();
    while i < len {
        let b = bytes[i];
        if b == b'[' {
            return Some(i);
        }

        if b == b'-' && i + 1 < len && bytes[i + 1] == b'>' {
            return Some(i);
        }

        i += 1;
    }

    None
}

impl<'ctx> BlockContext<'ctx> {
    pub(crate) fn with_scope(self, scope: ScopeContext<'_>) -> BlockContext<'_> {
        BlockContext {
            scope,
            locals: self.locals,
            static_locals: self.static_locals,
            variables_possibly_in_scope: self.variables_possibly_in_scope,
            conditionally_referenced_variable_ids: self.conditionally_referenced_variable_ids,
            assigned_variable_ids: self.assigned_variable_ids,
            possibly_assigned_variable_ids: self.possibly_assigned_variable_ids,
            derived_local_sources: self.derived_local_sources,
            foreach_variables: self.foreach_variables,
            closure_captured_variables: self.closure_captured_variables,
            closure_writes_static_properties: self.closure_writes_static_properties,
            pipe: self.pipe,
            class_string_sources: self.class_string_sources,
            object_alias_sources: self.object_alias_sources,
            possibly_undefined_variable_ids: self.possibly_undefined_variable_ids,
            referenced_counts: self.referenced_counts,
            references_in_scope: self.references_in_scope,
            uncertain_references: self.uncertain_references,
            references_to_external_scope: self.references_to_external_scope,
            references_possibly_from_confusing_scope: self.references_possibly_from_confusing_scope,
            by_reference_constraints: self.by_reference_constraints,
            flags: self.flags,
            clauses: self.clauses,
            reconciled_expression_clauses: self.reconciled_expression_clauses,
            known_functions: self.known_functions,
            known_constants: self.known_constants,
            break_types: self.break_types,
            finally_scope: self.finally_scope,
            catch_scope: self.catch_scope,
            forget_logs: self.forget_logs,
            parent_conflicting_clause_variables: self.parent_conflicting_clause_variables,
            loop_bounds: self.loop_bounds,
            if_body_context: None,
            logical_and_true_context: None,
            logical_or_false_context: None,
            control_actions: self.control_actions,
            possibly_thrown_exceptions: self.possibly_thrown_exceptions,
            possibly_thrown_generic_exceptions: self.possibly_thrown_generic_exceptions,
            possibly_thrown_exceptions_for_too_wide: self.possibly_thrown_exceptions_for_too_wide,
            possibly_thrown_generic_exceptions_for_too_wide: self.possibly_thrown_generic_exceptions_for_too_wide,
            definitely_initialized_properties: self.definitely_initialized_properties,
            possibly_initialized_properties: self.possibly_initialized_properties,
            definitely_uninitialized_property_ids: self.definitely_uninitialized_property_ids,
            unchecked_property_ids: self.unchecked_property_ids,
            definitely_called_methods: self.definitely_called_methods,
            called_methods: self.called_methods,
            calls_parent_initializer: self.calls_parent_initializer,
            active_method_call_assertions: self.active_method_call_assertions,
            class_type_relations: self.class_type_relations,
        }
    }

    pub(crate) fn has_same_class_type_relations(&self, other: &BlockContext<'_>) -> bool {
        self.class_type_relations == other.class_type_relations
    }

    /// Whether a closure at `span` is part of the right side of a pipe.
    #[inline]
    #[must_use]
    pub fn is_in_pipe_callable(&self, span: Span) -> bool {
        self.pipe.is_some_and(|(_, callable)| callable.contains(&span))
    }

    /// Whether the expression at `span` is the value that a pipe passes on.
    #[inline]
    #[must_use]
    pub fn is_pipe_input(&self, span: Span) -> bool {
        self.pipe.is_some_and(|(input, _)| input == span)
    }

    pub fn new(scope: ScopeContext<'ctx>, register_super_globals: bool) -> Self {
        Self {
            scope,
            locals: if register_super_globals { get_super_globals() } else { WordMap::default() },
            static_locals: WordSet::default(),
            variables_possibly_in_scope: WordSet::default(),
            conditionally_referenced_variable_ids: WordSet::default(),
            assigned_variable_ids: WordMap::default(),
            possibly_assigned_variable_ids: WordSet::default(),
            derived_local_sources: WordMap::default(),
            foreach_variables: WordSet::default(),
            closure_captured_variables: WordSet::default(),
            closure_writes_static_properties: false,
            pipe: None,
            class_string_sources: WordMap::default(),
            object_alias_sources: WordMap::default(),
            possibly_undefined_variable_ids: WordSet::default(),
            referenced_counts: WordMap::default(),
            references_in_scope: WordMap::default(),
            uncertain_references: WordMap::default(),
            references_to_external_scope: WordSet::default(),
            references_possibly_from_confusing_scope: WordSet::default(),
            by_reference_constraints: WordMap::default(),
            flags: BlockContextFlags::new(),
            clauses: Vec::new(),
            reconciled_expression_clauses: Vec::new(),
            known_functions: WordSet::default(),
            known_constants: WordSet::default(),
            break_types: Vec::new(),
            finally_scope: None,
            catch_scope: None,
            forget_logs: Vec::new(),
            parent_conflicting_clause_variables: WordSet::default(),
            loop_bounds: (0, 0),
            if_body_context: None,
            logical_and_true_context: None,
            logical_or_false_context: None,
            control_actions: ControlActionSet::new(),
            possibly_thrown_exceptions: WordMap::default(),
            possibly_thrown_generic_exceptions: HashSet::default(),
            possibly_thrown_exceptions_for_too_wide: WordMap::default(),
            possibly_thrown_generic_exceptions_for_too_wide: HashSet::default(),
            definitely_initialized_properties: WordSet::default(),
            possibly_initialized_properties: WordSet::default(),
            definitely_uninitialized_property_ids: WordSet::default(),
            unchecked_property_ids: WordSet::default(),
            definitely_called_methods: HashSet::default(),
            called_methods: HashSet::default(),
            calls_parent_initializer: None,
            active_method_call_assertions: WordMap::default(),
            class_type_relations: WordMap::default(),
        }
    }

    pub fn is_global_scope(&self) -> bool {
        self.scope.is_global()
    }

    /// Whatever runs while a generator or fiber is suspended may write the globals it bound with `global`, so they
    /// go back to the type they were bound with.
    pub fn forget_bound_globals(&mut self) {
        let globals: Vec<(Word, Rc<TUnion>)> = self
            .by_reference_constraints
            .iter()
            .filter(|(_, constraint)| matches!(constraint.source, ReferenceConstraintSource::Global))
            .map(|(variable_id, constraint)| {
                let bound_type = constraint
                    .constraint_type
                    .clone()
                    .or_else(|| get_global_variable_type(*variable_id))
                    .unwrap_or_else(|| Rc::new(get_mixed()));

                (*variable_id, bound_type)
            })
            .collect();

        if globals.is_empty() {
            return;
        }

        let is_global_member = |variable_id: Word| globals.iter().any(|(global, _)| var_has_root(variable_id, *global));
        self.locals.retain(|variable_id, _| !is_global_member(*variable_id));
        for (global, bound_type) in globals.iter() {
            self.locals.insert(*global, Rc::clone(bound_type));
        }

        let retains = |clause: &Rc<Clause>| clause.wedge || !clause.possibilities.keys().copied().any(is_global_member);
        self.clauses.retain(retains);
        self.reconciled_expression_clauses.retain(retains);
    }

    pub fn is_enclosing_scope_deprecated(&self) -> bool {
        if self.scope.get_function_like().is_some_and(|function_like| function_like.flags.is_deprecated()) {
            return true;
        }

        self.scope.get_class_like().is_some_and(|class_like| class_like.flags.is_deprecated())
    }

    pub fn update_references_possibly_from_confusing_scope(&mut self, confusing_scope_context: &BlockContext<'ctx>) {
        self.merge_references(confusing_scope_context);
        self.mark_references_possibly_from_confusing_scope(confusing_scope_context.get_reference_ids());
    }

    /// Records what each reference may refer to after a branch that this scope may have skipped.
    pub(crate) fn merge_references(&mut self, branch: &BlockContext<'ctx>) {
        for (reference, targets) in &branch.uncertain_references {
            self.uncertain_references.entry(*reference).or_default().extend(targets);
        }

        if self.references_in_scope == branch.references_in_scope {
            return;
        }

        for (references, others) in [
            (&self.references_in_scope, &branch.references_in_scope),
            (&branch.references_in_scope, &self.references_in_scope),
        ] {
            for (reference, target) in references {
                if others.get(reference) != Some(target) {
                    self.uncertain_references.entry(*reference).or_default().insert(*target);
                }
            }
        }
    }

    /// The other variables that a write to `variable_id` reaches, and whether it always reaches them.
    pub(crate) fn get_reference_aliases(&self, variable_id: Word) -> Vec<(Word, bool)> {
        if self.references_in_scope.is_empty() && self.uncertain_references.is_empty() {
            return Vec::new();
        }

        let certain = self
            .references_in_scope
            .iter()
            .map(|(reference, target)| (*reference, *target, !self.uncertain_references.contains_key(reference)));
        let uncertain = self
            .uncertain_references
            .iter()
            .flat_map(|(reference, targets)| targets.iter().map(|target| (*reference, *target, false)));
        let mut links: Vec<_> = certain
            .chain(uncertain)
            .filter(|(reference, target, _)| !reference.is_access_path() && !target.is_access_path())
            .collect();
        links.sort_unstable_by_key(|(_, _, always)| !always);

        let mut aliases = vec![(variable_id, true)];
        let mut index = 0;
        while let Some((current, reached)) = aliases.get(index).copied() {
            for (reference, target, always) in &links {
                let other = match current {
                    current if current == *reference => *target,
                    current if current == *target => *reference,
                    _ => continue,
                };

                if !aliases.iter().any(|(alias, _)| *alias == other) {
                    aliases.push((other, reached && *always));
                }
            }

            index += 1;
        }

        aliases.remove(0);
        aliases
    }

    /// The references bound in this scope, and those that may come from a confusing one.
    pub fn get_reference_ids(&self) -> (Vec<Word>, Vec<Word>) {
        (
            self.references_in_scope.keys().chain(self.references_to_external_scope.iter()).copied().collect(),
            self.references_possibly_from_confusing_scope.iter().copied().collect(),
        )
    }

    pub fn mark_references_possibly_from_confusing_scope(&mut self, (references, confusing): (Vec<Word>, Vec<Word>)) {
        for reference_id in references {
            if !self.references_in_scope.contains_key(&reference_id)
                && !self.references_to_external_scope.contains(&reference_id)
            {
                self.references_possibly_from_confusing_scope.insert(reference_id);
            }
        }

        self.references_possibly_from_confusing_scope.extend(confusing);
    }

    /// Marks the references a branch leaves behind; a branch that always returns or throws leaves only those
    /// bound before its body, unless a `catch` or `finally` may still run.
    pub fn update_references_after_branch(
        &mut self,
        branch_context: &BlockContext<'ctx>,
        references_before_body: (Vec<Word>, Vec<Word>),
        branch_ends: bool,
    ) {
        if branch_ends && self.catch_scope.is_none() && self.finally_scope.is_none() {
            self.mark_references_possibly_from_confusing_scope(references_before_body);
        } else {
            self.update_references_possibly_from_confusing_scope(branch_context);
        }
    }

    pub fn get_redefined_locals(
        &self,
        new_locals: &WordMap<Rc<TUnion>>,
        include_new_vars: bool,
        removed_vars: &mut WordSet,
    ) -> WordMap<Rc<TUnion>> {
        let mut redefined_vars = WordMap::default();
        let mut matched = 0;

        for (var_id, this_type) in &self.locals {
            if let Some(new_type) = new_locals.get(var_id) {
                matched += 1;
                if new_type != this_type {
                    redefined_vars.insert(*var_id, Rc::clone(this_type));
                }
            } else if include_new_vars {
                redefined_vars.insert(*var_id, Rc::clone(this_type));
            }
        }

        if matched < new_locals.len() {
            for var_id in new_locals.keys() {
                if !self.locals.contains_key(var_id) {
                    removed_vars.insert(*var_id);
                }
            }
        }

        redefined_vars
    }

    pub fn get_new_or_updated_locals(original_context: &Self, new_context: &Self) -> WordSet {
        let mut redefined_var_ids = WordSet::default();

        for (var_id, new_type) in &new_context.locals {
            if let Some(original_type) = original_context.locals.get(var_id) {
                if original_context.assigned_variable_ids.get(var_id).unwrap_or(&0)
                    != new_context.assigned_variable_ids.get(var_id).unwrap_or(&0)
                    || original_type != new_type
                {
                    redefined_var_ids.insert(*var_id);
                }
            } else {
                redefined_var_ids.insert(*var_id);
            }
        }

        redefined_var_ids
    }

    pub fn remove_reconciled_clause_refs(
        clauses: &Vec<Rc<Clause>>,
        changed_var_ids: &WordSet,
    ) -> (Vec<Rc<Clause>>, Vec<Rc<Clause>>) {
        let mut included_clauses = Vec::new();
        let mut rejected_clauses = Vec::new();

        'outer: for c in clauses {
            if c.wedge {
                included_clauses.push(Rc::clone(c));
                continue;
            }

            for (key, assertions) in &c.possibilities {
                for changed_var_id in changed_var_ids {
                    if changed_var_id == key
                        || var_has_root(*key, *changed_var_id)
                        || assertions.values().any(|assertion| {
                            assertion
                                .referenced_variable()
                                .is_some_and(|variable| var_has_root(variable, *changed_var_id))
                        })
                    {
                        rejected_clauses.push(Rc::clone(c));
                        continue 'outer;
                    }
                }
            }

            included_clauses.push(Rc::clone(c));
        }

        (included_clauses, rejected_clauses)
    }

    pub fn remove_reconciled_clauses(clauses: &Vec<Clause>, changed_var_ids: &WordSet) -> (Vec<Clause>, Vec<Clause>) {
        let mut included_clauses = Vec::new();
        let mut rejected_clauses = Vec::new();

        for clause in clauses {
            if Self::is_reconciled_clause(clause, changed_var_ids) {
                rejected_clauses.push(clause.clone());
            } else {
                included_clauses.push(clause.clone());
            }
        }

        (included_clauses, rejected_clauses)
    }

    /// Like [`Self::remove_reconciled_clause_refs`], but keeps the clauses that link several
    /// variables, such as a flag stored from a condition: the new types do not express them.
    pub(crate) fn partition_unreconciled_clauses(
        clauses: &Vec<Rc<Clause>>,
        changed_var_ids: &WordSet,
    ) -> (Vec<Rc<Clause>>, Vec<Rc<Clause>>) {
        let (mut included, rejected) = Self::remove_reconciled_clause_refs(clauses, changed_var_ids);
        let (linked, rejected): (Vec<_>, Vec<_>) =
            rejected.into_iter().partition(|clause| clause.possibilities.len() > 1);
        included.extend(linked);

        (included, rejected)
    }

    pub(crate) fn retain_unreconciled_clauses(clauses: &mut Vec<Rc<Clause>>, changed_var_ids: &WordSet) {
        clauses.retain(|clause| !Self::is_reconciled_clause(clause, changed_var_ids));
    }

    /// Whether narrowing these variables applied the clause. A relation between two variables, like `$a < $b`,
    /// stays: types cannot hold it, and narrowing does not break it.
    fn is_reconciled_clause(clause: &Clause, changed_var_ids: &WordSet) -> bool {
        clause.mentions_any(changed_var_ids)
            && !clause
                .possibilities
                .values()
                .all(|assertions| assertions.values().all(|assertion| assertion.referenced_variable().is_some()))
    }

    pub(crate) fn filter_clauses<'arena, A>(
        context: &mut Context<'ctx, 'arena, A>,
        remove_var_id: Word,
        clauses: Vec<Rc<Clause>>,
        new_type: Option<&TUnion>,
    ) -> Vec<Rc<Clause>>
    where
        A: Arena,
    {
        let mut clauses_to_keep = Vec::new();
        let mut other_clauses = Vec::new();

        'outer: for clause in clauses {
            for (var_id, assertions) in &clause.possibilities {
                if var_has_root(*var_id, remove_var_id)
                    || uses_variable_as_offset(var_id.as_bytes(), remove_var_id.as_bytes())
                    || assertions.values().any(|assertion| {
                        assertion.referenced_variable().is_some_and(|variable| var_has_root(variable, remove_var_id))
                    })
                {
                    continue 'outer;
                }
            }

            let keep_clause = should_keep_clause(&clause, remove_var_id, new_type);

            if keep_clause {
                clauses_to_keep.push(clause);
            } else {
                other_clauses.push(clause);
            }
        }

        if let Some(new_type) = new_type
            && !new_type.is_mixed()
        {
            for clause in other_clauses {
                let mut type_changed = false;
                let Some(possibilities) = clause.possibilities.get(&remove_var_id) else {
                    clauses_to_keep.push(clause);

                    continue;
                };

                for (_, assertion) in possibilities {
                    if assertion.is_negation() {
                        type_changed = true;
                        break;
                    }

                    let result_type = assertion_reconciler::reconcile(
                        context,
                        assertion,
                        Some(new_type),
                        None,
                        false,
                        None,
                        false,
                        false,
                    );

                    if result_type != *new_type {
                        type_changed = true;
                        break;
                    }
                }

                if !type_changed {
                    clauses_to_keep.push(clause);
                }
            }
        }

        clauses_to_keep
    }

    pub(crate) fn remove_variable_from_conflicting_clauses<'arena, A>(
        &mut self,
        context: &mut Context<'ctx, 'arena, A>,
        remove_var_id: Word,
        new_type: Option<&TUnion>,
    ) where
        A: Arena,
    {
        self.clauses =
            BlockContext::filter_clauses(context, remove_var_id, std::mem::take(&mut self.clauses), new_type);

        self.class_type_relations.retain(|source, targets| {
            if var_has_root(*source, remove_var_id) {
                return false;
            }

            targets.retain(|target| !var_has_root(*target, remove_var_id));
            !targets.is_empty()
        });

        self.class_string_sources
            .retain(|holder, source| !var_has_root(*holder, remove_var_id) && !var_has_root(*source, remove_var_id));
    }

    pub(crate) fn add_class_type_relation(&mut self, source: Word, target: Word) {
        if source != target {
            self.class_type_relations.entry(source).or_default().insert(target);
        }
    }

    pub(crate) fn get_class_type_relation_sources(&self, target: Word) -> WordSet {
        self.class_type_relations
            .iter()
            .filter_map(|(source, targets)| targets.contains(&target).then_some(*source))
            .collect()
    }

    pub(crate) fn retain_valid_class_type_relations(&mut self) {
        self.class_type_relations.retain(|source, targets| {
            if !self.locals.contains_key(source) {
                return false;
            }

            targets.retain(|target| self.locals.contains_key(target));
            !targets.is_empty()
        });
    }

    pub(crate) fn remove_descendants<'arena, A>(
        &mut self,
        context: &mut Context<'ctx, 'arena, A>,
        remove_var_id: Word,
        existing_type: &TUnion,
        new_type: Option<&TUnion>,
    ) where
        A: Arena,
    {
        self.remove_variable_from_conflicting_clauses(
            context,
            remove_var_id,
            if existing_type.is_mixed() { None } else { new_type },
        );

        self.locals.retain(|var_id, _| *var_id != remove_var_id);
        self.remove_access_paths_of(remove_var_id);
    }

    pub(crate) fn forget_locals(&mut self, mut forgets: impl FnMut(Word, &mut Rc<TUnion>) -> bool) {
        self.locals.retain(|variable_id, variable_type| {
            let forgotten = forgets(*variable_id, variable_type);
            if forgotten {
                for log in &self.forget_logs {
                    log.borrow_mut().insert(*variable_id);
                }
            }

            !forgotten
        });
    }

    pub(crate) fn forget_members<A>(
        &mut self,
        context: &mut Context<'ctx, '_, A>,
        members: impl IntoIterator<Item = Word>,
    ) where
        A: Arena,
    {
        for member in members {
            if self.locals.remove(&member).is_some() {
                self.remove_variable_from_conflicting_clauses(context, member, None);
            }
        }
    }

    pub(crate) fn remove_access_paths_of(&mut self, variable_id: Word) {
        self.forget_locals(|var_id, _| {
            var_id.may_be_access_path()
                && (var_has_root(var_id, variable_id)
                    || uses_variable_as_offset(var_id.as_bytes(), variable_id.as_bytes()))
        });
        self.object_alias_sources
            .retain(|alias, source| !var_has_root(*alias, variable_id) && !var_has_root(*source, variable_id));
    }

    /// Forgets what a true `in_array()` proved about an array whose items changed.
    pub(crate) fn forget_in_array_facts(&mut self, array_id: Word) {
        let is_fact = |key: &Word| {
            key.as_bytes().strip_prefix(array_id.as_bytes()).is_some_and(|rest| rest.starts_with(b"::in_array("))
        };

        if !self.locals.keys().any(is_fact) {
            return;
        }

        self.locals.retain(|key, _| !is_fact(key));
        self.clauses.retain(|clause| !clause.possibilities.keys().any(is_fact));
    }

    /// Registers a variable that is referenced conditionally, like in a property
    /// or array access (`$foo->bar`, `$foo[0]`).
    pub fn add_conditionally_referenced_variable(&mut self, var_name: &[u8]) {
        match find_accessor_separator(var_name) {
            None if var_name == b"$this" => {
                // Nothing
            }
            _ => {
                self.conditionally_referenced_variable_ids.insert(word(var_name));
            }
        }
    }

    /// Checks if a variable exists in the local scope, while also registering it
    /// as a conditionally referenced variable if it's part of an access chain.
    #[must_use]
    pub fn has_variable(&mut self, var_name: &[u8]) -> bool {
        self.has_variable_atom(word(var_name))
    }

    pub(crate) fn has_variable_atom(&mut self, var_atom: Word) -> bool {
        self.add_conditionally_referenced_variable_atom(var_atom.as_bytes(), var_atom);
        self.locals.contains_key(&var_atom)
    }

    /// Variant of [`add_conditionally_referenced_variable`] that accepts an
    /// already-interned [`Word`] together with the original string. Saves one
    /// `word()` lookup on the hot path that already has the atom available.
    pub fn add_conditionally_referenced_variable_atom(&mut self, var_name: &[u8], var_atom: Word) {
        match find_accessor_separator(var_name) {
            None if var_name == b"$this" => {
                // Nothing
            }
            _ => {
                self.conditionally_referenced_variable_ids.insert(var_atom);
            }
        }
    }

    /// Records the current type of `variable_id` in the enclosing `catch` and `finally` scopes, which see it if
    /// an exception is thrown before it is overwritten or unset. Before an assignment, the `finally` sees it only
    /// when there is no `catch` to pass through.
    pub(crate) fn record_type_before_overwrite<'arena, A>(
        &self,
        context: &Context<'ctx, 'arena, A>,
        variable_id: Word,
        is_unset: bool,
    ) where
        A: Arena,
    {
        let Some(variable_type) = self.locals.get(&variable_id) else {
            return;
        };

        let finally_scope = if is_unset || self.catch_scope.is_none() { self.finally_scope.as_ref() } else { None };
        for (scope, from_finally) in [(finally_scope, true), (self.catch_scope.as_ref(), false)] {
            let Some(scope) = scope else {
                continue;
            };

            let mut scope = scope.borrow_mut();
            let scope_type = match scope.locals.get(&variable_id) {
                Some(existing_type) => mago_codex::ttype::combine_union_types(
                    existing_type,
                    variable_type,
                    context.codebase,
                    context.settings.combiner_options(),
                ),
                None => {
                    let mut scope_type = (**variable_type).clone();
                    if from_finally && is_unset {
                        scope_type.set_possibly_undefined_from_try(true);
                    }

                    scope_type
                }
            };

            scope.locals.insert(variable_id, Rc::new(scope_type));
        }
    }

    pub(crate) fn remove_variable<'arena, A>(
        &mut self,
        var_name: &[u8],
        remove_descendants: bool,
        context: &mut Context<'ctx, 'arena, A>,
    ) where
        A: Arena,
    {
        let var_atom = word(var_name);
        if let Some(existing_type) = self.locals.remove(&var_atom)
            && remove_descendants
        {
            self.remove_descendants(context, var_atom, &existing_type, None);
        }

        self.assigned_variable_ids.remove(&var_atom);
        self.possibly_assigned_variable_ids.remove(&var_atom);
        self.conditionally_referenced_variable_ids.remove(&var_atom);
        self.derived_local_sources.remove(&var_atom);
        self.class_string_sources.retain(|holder, source| *holder != var_atom && !var_has_root(*source, var_atom));
        self.possibly_undefined_variable_ids.remove(&var_atom);
    }

    pub(crate) fn is_definitely_defined(&self, variable: Word) -> bool {
        self.locals.get(&variable).is_some_and(|variable_type| {
            !variable_type.possibly_undefined_from_try()
                && !(variable_type.possibly_undefined()
                    && (variable.is_access_path() || self.possibly_undefined_variable_ids.contains(&variable)))
        })
    }

    pub(crate) fn create_referenced_variable(&mut self, variable: Word) -> Option<Rc<TUnion>> {
        if self.is_definitely_defined(variable) {
            return None;
        }

        let existing = self.locals.get_mut(&variable)?;
        let mut created = existing.as_ref().clone().as_nullable();
        created.set_possibly_undefined(false, Some(false));
        *existing = Rc::new(created);
        self.possibly_undefined_variable_ids.remove(&variable);

        Some(Rc::clone(existing))
    }

    /// The variables `outer` defines that this block may have unset.
    pub(crate) fn get_newly_possibly_undefined_variables(
        &self,
        outer: &BlockContext<'ctx>,
    ) -> impl Iterator<Item = Word> {
        self.possibly_undefined_variable_ids.iter().copied().filter(|id| {
            !id.is_access_path()
                && self.locals.get(id).is_some_and(|ty| ty.possibly_undefined())
                && outer.locals.get(id).is_some_and(|ty| !ty.possibly_undefined())
        })
    }

    /// Takes `variable_id` out of the reference it belongs to and keeps the other variables in it linked.
    pub(crate) fn detach_reference(&mut self, variable_id: Word) {
        let target = self.references_in_scope.get(&variable_id).copied().filter(|target| !target.is_access_path());
        let uncertain_targets = self.uncertain_references.remove(&variable_id).unwrap_or_default();
        for targets in self.uncertain_references.values_mut() {
            if targets.remove(&variable_id) {
                targets.extend(target.iter().chain(&uncertain_targets));
            }
        }
        self.uncertain_references.retain(|reference, targets| {
            targets.remove(reference);
            !targets.is_empty()
        });

        if let Some(reference_count) = self.referenced_counts.get(&variable_id)
            && *reference_count > 0
        {
            // The candidates are sorted so the new root does not depend on map iteration order.
            let mut references = vec![];
            for (reference, referenced) in &self.references_in_scope {
                if *referenced == variable_id {
                    references.push(*reference);
                }
            }

            references.sort_unstable();
            for reference in &references {
                self.references_in_scope.remove(reference);
                if !uncertain_targets.is_empty() {
                    self.uncertain_references.entry(*reference).or_default().extend(&uncertain_targets);
                }
            }

            debug_assert!(
                !references.is_empty(),
                "No references found for variable {}, even though it has a reference count of {reference_count}",
                BytesDisplay(variable_id.as_bytes())
            );

            if !references.is_empty() {
                self.referenced_counts.remove(&variable_id);

                let root = target.unwrap_or_else(|| references.remove(0));
                references.retain(|reference| *reference != root);
                if !references.is_empty() {
                    *self.referenced_counts.entry(root).or_insert(0) += references.len() as u32;
                    for reference in references {
                        self.references_in_scope.insert(reference, root);
                    }
                }
            }
        }

        if self.references_in_scope.contains_key(&variable_id) {
            self.decrement_reference_count(variable_id.as_bytes());
            self.references_in_scope.remove(&variable_id);
        }
    }

    pub fn remove_possible_reference(&mut self, remove_var_id: &[u8]) {
        let remove_var_atom = word(remove_var_id);
        self.detach_reference(remove_var_atom);

        self.references_to_external_scope.remove(&remove_var_atom);

        self.locals.remove(&remove_var_atom);
        self.variables_possibly_in_scope.remove(&remove_var_atom);
        self.assigned_variable_ids.remove(&remove_var_atom);
        self.possibly_assigned_variable_ids.remove(&remove_var_atom);
        self.conditionally_referenced_variable_ids.remove(&remove_var_atom);
        self.derived_local_sources.remove(&remove_var_atom);
        self.class_string_sources
            .retain(|holder, source| *holder != remove_var_atom && !var_has_root(*source, remove_var_atom));
        self.possibly_undefined_variable_ids.remove(&remove_var_atom);
    }

    pub fn update<A>(
        &mut self,
        context: &mut Context<'ctx, '_, A>,
        start_block_context: &Self,
        end_block_context: &mut Self,
        has_leaving_statements: bool,
        vars_to_update: &WordMap<Rc<TUnion>>,
        updated_vars: &mut WordSet,
    ) where
        A: Arena,
    {
        self.update_locals(
            context,
            &start_block_context.locals,
            end_block_context,
            has_leaving_statements,
            vars_to_update,
            updated_vars,
        );

        for updated_var in updated_vars.iter() {
            self.class_string_sources
                .retain(|holder, source| *holder != *updated_var && !var_has_root(*source, *updated_var));
        }
    }

    pub(crate) fn update_locals<A>(
        &mut self,
        context: &mut Context<'ctx, '_, A>,
        start_locals: &WordMap<Rc<TUnion>>,
        end_block_context: &mut Self,
        has_leaving_statements: bool,
        vars_to_update: &WordMap<Rc<TUnion>>,
        updated_vars: &mut WordSet,
    ) where
        A: Arena,
    {
        if vars_to_update.is_empty() {
            return;
        }

        for (variable_id, old_type) in start_locals {
            let Some(else_type) = vars_to_update.get(variable_id) else {
                continue;
            };

            let new_type = if !has_leaving_statements && end_block_context.has_variable_atom(*variable_id) {
                end_block_context.locals.get(variable_id).cloned()
            } else {
                None
            };

            let Some(existing_type) = self.locals.get(variable_id).map(std::convert::AsRef::as_ref).cloned() else {
                if let Some(new_type) = new_type {
                    self.locals.insert(*variable_id, new_type);
                    updated_vars.insert(*variable_id);
                }

                continue;
            };

            if let Some(new_type) = &new_type
                && existing_type.eq(old_type.as_ref())
            {
                if !old_type.eq(new_type) {
                    self.locals.insert(
                        *variable_id,
                        combine_union_types_rc(else_type, new_type, context.codebase, CombinerOptions::default()),
                    );
                }

                continue;
            }

            let old_type = old_type.as_ref().clone();

            let should_substitute = match &new_type {
                Some(new_type) => !old_type.eq(new_type),
                None => existing_type.types.len() > 1,
            };

            let resulting_type = if should_substitute {
                updated_vars.insert(*variable_id);

                substitute_types(context, existing_type, old_type, new_type.as_deref())
            } else {
                existing_type
            };

            self.locals.insert(*variable_id, Rc::new(resulting_type));
        }
    }

    /// Decrement the reference count of the variable that $`ref_id` is referring to. This needs to
    /// be done before $`ref_id` is changed to no longer reference its currently referenced variable,
    /// for example by unsetting, reassigning to another reference, or being shadowed by a global.
    pub fn decrement_reference_count(&mut self, ref_id: &[u8]) -> bool {
        let ref_atom = word(ref_id);
        let Some(ref_target) = self.references_in_scope.get(&ref_atom) else {
            return false;
        };

        let Some(reference_count) = self.referenced_counts.get_mut(ref_target) else {
            return false;
        };

        if *reference_count < 1 {
            return false;
        }

        *reference_count -= 1;

        true
    }
}

impl std::fmt::Display for ReferenceConstraintSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReferenceConstraintSource::Global => write!(f, "global"),
            ReferenceConstraintSource::Static => write!(f, "static"),
            ReferenceConstraintSource::Parameter => write!(f, "parameter"),
            ReferenceConstraintSource::Argument => write!(f, "argument"),
            ReferenceConstraintSource::Property => write!(f, "property"),
        }
    }
}

fn substitute_types<A>(
    context: &mut Context<'_, '_, A>,
    existing_type: TUnion,
    old_type: TUnion,
    new_type: Option<&TUnion>,
) -> TUnion
where
    A: Arena,
{
    if existing_type.is_mixed() || existing_type.is_never() || existing_type.eq(&old_type) {
        return existing_type;
    }

    let updated_type = subtract_union_types(context, existing_type, old_type);

    add_optional_union_type(updated_type, new_type, context.codebase)
}

/// Subtracts the types in `type_to_remove` from `existing_type`.
///
/// This function iterates through each atomic type in `existing_type`. For each of these,
/// it iteratively applies the logic of "is not `atomic_from_remove_set`" for every
/// atomic type in `type_to_remove`. This effectively refines each part of `existing_type`
/// to exclude any possibilities covered by `type_to_remove`.
///
/// This is primarily useful for determining remaining possible types for a match subject
/// after some conditional arms have been considered.
///
/// # Arguments
///
/// * `context` - The reconciliation context, and providing access to codebase.
/// * `existing_type` - The initial `TUnion` type (the minuend).
/// * `type_to_remove` - The `TUnion` type whose components should be subtracted from `existing_type`.
///
/// # Returns
///
/// A new `TUnion` representing `existing_type - type_to_remove`.
pub fn subtract_union_types<A>(
    context: &mut Context<'_, '_, A>,
    existing_type: TUnion,
    type_to_remove: TUnion,
) -> TUnion
where
    A: Arena,
{
    if existing_type == type_to_remove {
        return get_never();
    }

    if !(existing_type.has_literal_value() && type_to_remove.has_literal_value())
        && union_comparator::is_contained_by(
            context.codebase,
            &existing_type,
            &type_to_remove,
            false,
            false,
            true,
            &mut ComparisonResult::new(),
        )
    {
        return existing_type;
    }

    let mut result = existing_type;
    for atomic in type_to_remove.types.into_owned() {
        let assertion = Assertion::IsNotType(atomic);
        let key = result.get_id();

        result = negated_assertion_reconciler::reconcile(context, &assertion, &result, None, key, None, true);
        if result.is_never() {
            break;
        }
    }

    result
}

fn should_keep_clause(clause: &Rc<Clause>, remove_var_id: Word, new_type: Option<&TUnion>) -> bool {
    if let Some(possibilities) = clause.possibilities.get(&remove_var_id) {
        if possibilities.len() == 1
            && let Some((_, Assertion::IsType(assertion_type))) = possibilities.first()
            && let Some(new_type) = new_type
            && new_type.is_single()
        {
            return new_type.get_single() == assertion_type;
        }

        false
    } else {
        true
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use mago_algebra::AssertionMap;
    use mago_algebra::clause::Clause;
    use mago_codex::assertion::Assertion;
    use mago_codex::context::ScopeContext;
    use mago_codex::reference::ReferenceOrigin;
    use mago_codex::ttype::get_mixed;
    use mago_span::Span;
    use mago_word::WordSet;
    use mago_word::word;

    use super::BlockContext;

    fn block_context_with_locals(vars: &[&str]) -> BlockContext<'static> {
        let mut block_context = BlockContext::new(ScopeContext::new(ReferenceOrigin::File(word("test.php"))), false);
        for variable in vars {
            let variable_atom = word(variable);
            block_context.locals.insert(variable_atom, Rc::new(get_mixed()));
            block_context.variables_possibly_in_scope.insert(variable_atom);
        }

        block_context
    }

    #[test]
    fn has_variable_tracks_plain_and_access_variables_but_not_this() {
        let variables = ["$this", "$plain", "$this->property", "$plain[0]", "$missing"];
        for use_atom in [false, true] {
            let mut context = block_context_with_locals(&variables[..4]);
            for (index, variable) in variables.iter().enumerate() {
                let exists = if use_atom {
                    context.has_variable_atom(word(variable))
                } else {
                    context.has_variable(variable.as_bytes())
                };
                assert_eq!(exists, index < 4);
                assert_eq!(context.conditionally_referenced_variable_ids.contains(&word(variable)), index != 0);
            }
            assert_eq!(context.conditionally_referenced_variable_ids.len(), 4);
            assert_eq!(context.locals.len(), 4);
        }
    }

    #[test]
    fn retaining_unreconciled_clauses_keeps_order_sharing_and_exact_variable_matching() {
        let clauses = [
            ("$changed", Assertion::IsIsset, false),
            ("$changed['child']", Assertion::IsIsset, false),
            ("$other", Assertion::IsLessThanVariable(word("$changed")), false),
            ("$other", Assertion::IsLessThanVariable(word("$changed['child']")), false),
            ("$unrelated", Assertion::IsIsset, false),
            ("$changed", Assertion::IsIsset, true),
        ]
        .into_iter()
        .map(|(variable, assertion, wedge)| {
            Rc::new(Clause::new(
                AssertionMap::from_iter([(word(variable), AssertionMap::from_iter([(0, assertion)]))]),
                Span::dummy(0, 1),
                Span::dummy(0, 1),
                Some(wedge),
                None,
                None,
            ))
        })
        .collect::<Vec<_>>();
        let changed = WordSet::from_iter([word("$changed")]);
        let mut retained = clauses.clone();
        BlockContext::retain_unreconciled_clauses(&mut retained, &changed);

        let expected = [1, 2, 3, 4, 5];
        assert_eq!(retained.len(), expected.len());
        assert!(retained.iter().zip(expected).all(|(actual, index)| Rc::ptr_eq(actual, &clauses[index])));

        let owned = clauses.iter().map(|clause| clause.as_ref().clone()).collect();
        let (included, rejected) = BlockContext::remove_reconciled_clauses(&owned, &changed);
        assert_eq!(included.len(), retained.len());
        assert_eq!(rejected.len(), 1);
        assert!(included.iter().zip(&retained).all(|(a, b)| a.possibilities == b.possibilities && a.wedge == b.wedge));
    }

    #[test]
    fn remove_possible_reference_preserves_promoted_reference_counts() {
        let mut block_context = block_context_with_locals(&["$a", "$b", "$c"]);

        // Model: $b =& $a; $c =& $b.
        block_context.references_in_scope.insert(word("$b"), word("$a"));
        block_context.references_in_scope.insert(word("$c"), word("$b"));
        block_context.referenced_counts.insert(word("$a"), 1);
        block_context.referenced_counts.insert(word("$b"), 1);

        block_context.remove_possible_reference(b"$a");

        // $b is promoted to root, but still has $c pointing to it.
        assert_eq!(block_context.references_in_scope.get(&word("$c")).copied(), Some(word("$b")));
        assert_eq!(block_context.referenced_counts.get(&word("$b")).copied(), Some(1));

        // Removing $b should re-root $c and clear dangling reference links.
        block_context.remove_possible_reference(b"$b");
        assert!(!block_context.references_in_scope.contains_key(&word("$c")));
    }

    #[test]
    fn remove_possible_reference_adds_to_existing_promoted_count() {
        let mut block_context = block_context_with_locals(&["$a", "$b", "$c", "$d"]);

        // Model before removal:
        // $b =& $a, $c =& $a, and $d =& $b.
        block_context.references_in_scope.insert(word("$b"), word("$a"));
        block_context.references_in_scope.insert(word("$c"), word("$a"));
        block_context.references_in_scope.insert(word("$d"), word("$b"));
        block_context.referenced_counts.insert(word("$a"), 2);
        block_context.referenced_counts.insert(word("$b"), 1);

        block_context.remove_possible_reference(b"$a");

        // $b is promoted and keeps its prior 1, plus 1 reassigned reference from $c.
        assert_eq!(block_context.referenced_counts.get(&word("$b")).copied(), Some(2));
        assert_eq!(block_context.references_in_scope.get(&word("$c")).copied(), Some(word("$b")));
        assert_eq!(block_context.references_in_scope.get(&word("$d")).copied(), Some(word("$b")));
    }

    #[test]
    fn remove_possible_reference_sets_promoted_count_when_missing() {
        let mut block_context = block_context_with_locals(&["$a", "$b", "$c"]);

        // Model before removal:
        // $b =& $a, $c =& $a with no prior count entry for $b.
        block_context.references_in_scope.insert(word("$b"), word("$a"));
        block_context.references_in_scope.insert(word("$c"), word("$a"));
        block_context.referenced_counts.insert(word("$a"), 2);

        block_context.remove_possible_reference(b"$a");

        // $b becomes primary and should have count 1 (the reassigned $c).
        assert_eq!(block_context.referenced_counts.get(&word("$b")).copied(), Some(1));
        assert_eq!(block_context.references_in_scope.get(&word("$c")).copied(), Some(word("$b")));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "No references found for variable")]
    fn remove_possible_reference_panics_on_stale_counts_in_debug() {
        let mut block_context = block_context_with_locals(&["$stale"]);
        block_context.referenced_counts.insert(word("$stale"), 1);

        // No references_in_scope entry for $stale -> intentional debug panic.
        block_context.remove_possible_reference(b"$stale");
    }
}
