use std::rc::Rc;

use foldhash::HashSet;

use mago_algebra::AssertionMap;
use mago_algebra::assertion_set::AssertionSet;
use mago_algebra::clause::Clause;
use mago_algebra::saturated::SaturatedClauses;
use mago_codex::ttype::union::TUnion;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;

use crate::context::block::BlockContext;
use crate::context::scope::control_action::ControlActionSet;

#[derive(Clone, Debug, Default)]
pub struct IfScope<'ctx> {
    pub new_variables: Option<WordMap<Rc<TUnion>>>,
    pub new_variables_possibly_in_scope: WordSet,
    pub possibly_defined_variable_types: WordMap<Rc<TUnion>>,
    pub redefined_variables: Option<WordMap<Rc<TUnion>>>,
    pub assigned_variable_ids: Option<WordMap<u32>>,
    pub possibly_assigned_variable_ids: WordSet,
    pub possibly_redefined_variables: WordMap<Rc<TUnion>>,
    pub updated_variables: WordSet,
    pub negated_types: AssertionMap<Word, AssertionSet>,
    pub applied_negated_type_counts: WordMap<usize>,
    pub conditionally_changed_variable_ids: WordSet,
    pub negated_clauses: SaturatedClauses,
    pub reasonable_clauses: Vec<Rc<Clause>>,
    pub final_actions: ControlActionSet,
    pub if_actions: ControlActionSet,
    pub post_leaving_if_context: Option<BlockContext<'ctx>>,
    /// Properties definitely initialized in ALL branches (intersection).
    /// None = no branches processed yet. Some(set) = intersection across branches.
    pub definitely_initialized_properties: Option<WordSet>,
    /// Property access paths definitely known to be uninitialized in ALL continuing branches.
    pub definitely_uninitialized_property_ids: Option<WordSet>,
    /// Methods definitely called in ALL branches (intersection).
    /// None = no branches processed yet. Some(set) = intersection across branches.
    pub definitely_called_methods: Option<HashSet<Word>>,
    pub unset_variables: Option<WordSet>,
    pub possibly_unset_variables: WordSet,
    pub removed_variables: WordSet,
    pub else_is_unreachable: bool,
}

impl IfScope<'_> {
    pub fn new() -> Self {
        Self {
            new_variables: None,
            new_variables_possibly_in_scope: WordSet::default(),
            possibly_defined_variable_types: WordMap::default(),
            redefined_variables: None,
            assigned_variable_ids: None,
            possibly_assigned_variable_ids: WordSet::default(),
            possibly_redefined_variables: WordMap::default(),
            updated_variables: WordSet::default(),
            negated_types: AssertionMap::default(),
            applied_negated_type_counts: WordMap::default(),
            conditionally_changed_variable_ids: WordSet::default(),
            negated_clauses: SaturatedClauses::default(),
            reasonable_clauses: Vec::default(),
            final_actions: ControlActionSet::new(),
            if_actions: ControlActionSet::new(),
            post_leaving_if_context: None,
            definitely_initialized_properties: None,
            definitely_uninitialized_property_ids: None,
            definitely_called_methods: None,
            unset_variables: None,
            possibly_unset_variables: WordSet::default(),
            removed_variables: WordSet::default(),
            else_is_unreachable: false,
        }
    }
}
