use std::rc::Rc;

use mago_word::WordMap;
use mago_word::WordSet;

use mago_codex::ttype::union::TUnion;
use mago_span::Span;

use crate::context::scope::control_action::ControlActionSet;

#[derive(Clone, Debug)]
pub struct LoopScope {
    pub span: Span,
    pub iteration_count: usize,
    pub parent_context_variables: WordMap<Rc<TUnion>>,
    pub redefined_loop_variables: WordMap<Rc<TUnion>>,
    pub possibly_redefined_loop_variables: WordMap<Rc<TUnion>>,
    pub possibly_redefined_loop_parent_variables: WordMap<Rc<TUnion>>,
    pub possibly_defined_loop_parent_variables: WordMap<Rc<TUnion>>,
    pub parent_variables_at_continues: WordMap<Rc<TUnion>>,
    pub forgotten_at_breaks: WordSet,
    pub forgotten_at_continues: WordSet,
    pub possibly_defined_loop_variables: WordMap<Rc<TUnion>>,
    pub seeded_loop_variables: WordMap<Rc<TUnion>>,
    pub variables_defined_at_every_break: Option<WordSet>,
    pub variables_defined_at_every_continue: Option<WordSet>,
    pub variables_defined_by_condition: WordSet,
    pub assignment_targets: WordSet,
    pub tracks_assignment_targets: bool,
    /// The `foreach` key and value targets, which the loop header assigns again before every pass.
    pub header_assigned_variables: WordSet,
    pub variables_possibly_in_scope: WordSet,
    pub final_actions: ControlActionSet,
    pub truthy_pre_conditions: bool,
    pub condition_always_false: bool,
    pub body_end_is_reached: bool,
    pub parent_loop: Option<Box<LoopScope>>,
}

impl LoopScope {
    pub fn new(span: Span, parent_context_vars: WordMap<Rc<TUnion>>, parent_loop: Option<Box<LoopScope>>) -> Self {
        Self {
            span,
            parent_context_variables: parent_context_vars,
            iteration_count: 0,
            redefined_loop_variables: WordMap::default(),
            possibly_redefined_loop_variables: WordMap::default(),
            possibly_redefined_loop_parent_variables: WordMap::default(),
            possibly_defined_loop_parent_variables: WordMap::default(),
            parent_variables_at_continues: WordMap::default(),
            forgotten_at_breaks: WordSet::default(),
            forgotten_at_continues: WordSet::default(),
            possibly_defined_loop_variables: WordMap::default(),
            seeded_loop_variables: WordMap::default(),
            variables_defined_at_every_break: None,
            variables_defined_at_every_continue: None,
            variables_defined_by_condition: WordSet::default(),
            assignment_targets: WordSet::default(),
            tracks_assignment_targets: false,
            header_assigned_variables: WordSet::default(),
            final_actions: ControlActionSet::new(),
            variables_possibly_in_scope: WordSet::default(),
            parent_loop,
            truthy_pre_conditions: true,
            condition_always_false: false,
            body_end_is_reached: true,
        }
    }

    pub fn with_parent_loop(self, parent_loop: Option<Box<LoopScope>>) -> Self {
        Self { parent_loop, ..self }
    }
}
