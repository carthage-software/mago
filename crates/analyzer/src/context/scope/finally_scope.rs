use std::rc::Rc;

use foldhash::HashSet;
use mago_codex::ttype::union::TUnion;
use mago_span::Span;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;

#[derive(Clone, Debug)]
pub struct FinallyScope {
    pub locals: WordMap<Rc<TUnion>>,
    pub break_depth: usize,
    pub jumps: Vec<FinallyJump>,
    /// Constructor returns this `finally` runs before, with the properties initialized and the `$this` methods
    /// called at each.
    pub constructor_returns: Vec<(Span, WordSet, HashSet<Word>)>,
}

#[derive(Clone, Debug)]
pub struct FinallyJump {
    pub target_index: usize,
    pub is_continue: bool,
    pub locals: WordMap<Rc<TUnion>>,
}

impl FinallyScope {
    pub fn new() -> Self {
        Self { locals: WordMap::default(), break_depth: 0, jumps: Vec::new(), constructor_returns: Vec::new() }
    }
}

impl Default for FinallyScope {
    fn default() -> Self {
        Self::new()
    }
}
