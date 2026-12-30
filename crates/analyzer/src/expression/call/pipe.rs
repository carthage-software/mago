use foldhash::HashMap;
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
use crate::expression::call::analyze_invocation_arguments_source;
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
        let outer_pipe = block_context.pipe.replace((self.input.span(), self.callable.span()));
        if let Expression::PartialApplication(partial) = self.callable.unparenthesized()
            && let Some(call) = new_synthetic_piped_call(context.arena, self.input, partial)
        {
            let result = call.analyze(context, block_context, artifacts);
            block_context.pipe = outer_pipe;
            result?;

            if let Some(call_type) = artifacts.get_rc_expression_type(&call).cloned() {
                artifacts.remove_expression_type(&get_expression_range(&call));
                artifacts.set_rc_expression_type(self, call_type);
            }

            return Ok(());
        }

        let arguments_source = InvocationArgumentsSource::PipeInput(self);
        if let closure @ (Expression::Closure(_) | Expression::ArrowFunction(_)) = self.callable.unparenthesized() {
            analyze_invocation_arguments_source(context, block_context, artifacts, &arguments_source)?;
            artifacts.analyzed_pipe_input = Some(self.input.span());
            if let Some(input_type) = artifacts.get_expression_type(self.input).cloned() {
                artifacts.closure_signature_hints.insert(closure.span(), (HashMap::from_iter([(0, input_type)]), None));
            }
        }

        let mut template_result = TemplateResult::default();
        let (invocation_targets, _) =
            resolve_targets(context, block_context, artifacts, self.callable, &mut template_result)?;

        let result = analyze_invocation_targets(
            context,
            block_context,
            artifacts,
            vec![template_result; invocation_targets.len()],
            invocation_targets,
            arguments_source,
            self.span(),
            None,
            false,
            false,
            false, // object_has_nullsafe_null - not applicable for pipe expressions
        );
        block_context.pipe = outer_pipe;
        artifacts.analyzed_pipe_input = None;

        result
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
