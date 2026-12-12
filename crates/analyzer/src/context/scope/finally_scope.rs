use std::rc::Rc;

use mago_codex::ttype::union::TUnion;
use mago_word::WordMap;

#[derive(Clone, Debug)]
pub struct FinallyScope {
    pub locals: WordMap<Rc<TUnion>>,
    pub break_depth: usize,
    pub jumps: Vec<FinallyJump>,
}

#[derive(Clone, Debug)]
pub struct FinallyJump {
    pub target_index: usize,
    pub is_continue: bool,
    pub locals: WordMap<Rc<TUnion>>,
}

impl FinallyScope {
    pub fn new() -> Self {
        Self { locals: WordMap::default(), break_depth: 0, jumps: Vec::new() }
    }
}

impl Default for FinallyScope {
    fn default() -> Self {
        Self::new()
    }
}
