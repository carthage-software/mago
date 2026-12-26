use mago_allocator::Arena;
use mago_codex::ttype::template::TemplateResult;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Pipe;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::get_expression_range;
use crate::common::synthetic::new_synthetic_piped_call;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::call::analyze_invocation_targets;
use crate::expression::call::function_call::resolve_targets;
use crate::invocation::InvocationArgumentsSource;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Pipe<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let outer_pipe_callable = block_context.pipe_callable.replace(self.callable.span());
        if let Expression::PartialApplication(partial) = self.callable.unparenthesized()
            && let Some(call) = new_synthetic_piped_call(context.arena, self.input, partial)
        {
            let result = call.analyze(context, block_context, artifacts);
            block_context.pipe_callable = outer_pipe_callable;
            result?;

            if let Some(call_type) = artifacts.get_rc_expression_type(&call).cloned() {
                artifacts.remove_expression_type(&get_expression_range(&call));
                artifacts.set_rc_expression_type(self, call_type);
            }

            return Ok(());
        }

        let mut template_result = TemplateResult::default();
        let result = resolve_targets(context, block_context, artifacts, self.callable, &mut template_result);
        block_context.pipe_callable = outer_pipe_callable;
        let (invocation_targets, _) = result?;

        analyze_invocation_targets(
            context,
            block_context,
            artifacts,
            vec![template_result; invocation_targets.len()],
            invocation_targets,
            InvocationArgumentsSource::PipeInput(self),
            self.span(),
            None,
            false,
            false,
            false, // object_has_nullsafe_null - not applicable for pipe expressions
        )
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = pipe_expression_too_many_args,
        code = indoc! {r#"
            <?php

            function do_nothing(): void { return; }

            "foo" |> do_nothing(...);
        "#},
        issues = [
            IssueCode::TooManyArguments,
        ],
    }

    test_analysis! {
        name = pipe_expression_too_few_args,
        code = indoc! {r#"
            <?php

            function do_nothing(int $_a, int $_b): void { return; }

            "foo" |> do_nothing(...);
        "#},
        issues = [
            IssueCode::InvalidArgument, // "foo" is not an int
            IssueCode::TooFewArguments,
        ],
    }

    test_analysis! {
        name = pipe_expression_exact_args,
        code = indoc! {"
            <?php

            function do_nothing(int $_a): void { return; }

            123 |> do_nothing(...);
        "},
    }
}
