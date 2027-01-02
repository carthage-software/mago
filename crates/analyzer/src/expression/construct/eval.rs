use mago_allocator::Arena;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_string;
use mago_syntax::cst::EvalConstruct;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::common::construct::ConstructInput;
use crate::common::construct::analyze_construct_inputs;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for EvalConstruct<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_construct_inputs(
            context,
            block_context,
            artifacts,
            "eval",
            self.eval.span,
            ConstructInput::Expression(self.value),
            &get_string(),
            false, // is_variadic
            false, // is_optional
            true,  // has_side_effects
        )?;

        block_context.flags.set_has_extracted_variables(true);
        artifacts.set_expression_type(self, get_mixed());

        Ok(())
    }
}
