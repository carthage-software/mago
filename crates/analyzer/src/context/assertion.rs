use mago_names::ResolvedNames;
use mago_word::Word;

use mago_codex::metadata::CodebaseMetadata;
use mago_syntax::cst::Access;
use mago_syntax::cst::Expression;

use crate::utils::expression::expression_has_observable_side_effect;
use crate::utils::expression::get_expression_id;
use crate::utils::misc::unwrap_expression;

#[derive(Debug)]
pub struct AssertionContext<'ctx, 'arena, A> {
    pub resolved_names: &'ctx ResolvedNames<'arena>,
    pub arena: &'arena A,
    pub codebase: &'ctx CodebaseMetadata,
    pub this_class_name: Option<Word>,
    pub trust_existence_checks: bool,
    pub strict_arithmetic: bool,
    /// The condition of a loop, read with the types of its first pass: a later pass may change any operand.
    pub loop_condition: bool,
}

impl<A> AssertionContext<'_, '_, A> {
    #[inline]
    pub fn get_expression_id(&self, expression: &Expression<'_>) -> Option<Word> {
        if has_side_effecting_offset(expression) {
            return None;
        }

        get_expression_id(expression, self.this_class_name, self.resolved_names, Some(self.codebase))
    }
}

/// Whether an offset along `expression`'s access chain changes state, as `$a[$i++]` does: each evaluation reads
/// another element, so a fact about one evaluation says nothing about the next.
fn has_side_effecting_offset(expression: &Expression<'_>) -> bool {
    match unwrap_expression(expression) {
        Expression::ArrayAccess(access) => {
            expression_has_observable_side_effect(access.index) || has_side_effecting_offset(access.array)
        }
        Expression::Access(Access::Property(access)) => has_side_effecting_offset(access.object),
        Expression::Access(Access::NullSafeProperty(access)) => has_side_effecting_offset(access.object),
        _ => false,
    }
}

impl<A> Clone for AssertionContext<'_, '_, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for AssertionContext<'_, '_, A> {}
