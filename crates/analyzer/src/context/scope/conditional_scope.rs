use std::rc::Rc;

use mago_codex::ttype::union::TUnion;
use mago_word::WordMap;
use mago_word::WordSet;

use crate::context::block::BlockContext;

#[derive(Debug, Clone)]
pub struct IfConditionalScope<'ctx> {
    pub if_body_context: BlockContext<'ctx>,
    pub post_if_context: BlockContext<'ctx>,
    pub conditionally_referenced_variable_ids: WordSet,
    pub assigned_in_conditional_variable_ids: WordMap<u32>,
    pub pre_condition_locals: WordMap<Rc<TUnion>>,
}
