use mago_allocator::Arena;
use mago_codex::ttype::get_bool;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_true;
use mago_syntax::cst::EmptyConstruct;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Variable;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block_flags::BlockContextFlags;
use crate::error::AnalysisError;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for EmptyConstruct<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let was_inside_isset = block_context.flags.inside_isset();
        let was_inside_coalesce = block_context.flags.inside_coalesce();
        block_context.flags.set_inside_isset(true);
        block_context.flags.set_inside_coalesce(false);
        if matches!(self.value, Expression::Variable(Variable::Indirect(_) | Variable::Nested(_))) {
            block_context.flags.insert(BlockContextFlags::QUIET_VARIABLE_NAME);
        }

        self.value.analyze(context, block_context, artifacts)?;
        block_context.flags.set_inside_isset(was_inside_isset);
        block_context.flags.set_inside_coalesce(was_inside_coalesce);

        artifacts.set_expression_type(
            self,
            match artifacts.get_expression_type(&self.value) {
                Some(value_type) if value_type.possibly_undefined() => get_bool(),
                Some(value_type) if value_type.is_always_truthy() => {
                    get_false().with_from_docblock(value_type.from_docblock())
                }
                Some(value_type) if value_type.is_always_falsy() => {
                    get_true().with_from_docblock(value_type.from_docblock())
                }
                _ => get_bool(),
            },
        );

        Ok(())
    }
}
