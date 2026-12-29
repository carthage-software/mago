use mago_algebra::AssertionMap;
use mago_algebra::clause::Clause;
use mago_algebra::find_satisfying_assignments;
use mago_algebra::saturate_clauses;
use mago_allocator::Arena;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::DoWhile;
use mago_word::WordSet;
use std::rc::Rc;

use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::union::TUnion;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::BreakContext;
use crate::context::scope::control_action::ControlAction;
use crate::context::scope::loop_scope::LoopScope;
use crate::error::AnalysisError;
use crate::formula::get_formula;
use crate::formula::negate_or_synthesize;
use crate::formula::remove_clauses_with_mixed_variables;
use crate::reconciler::reconcile_keyed_types;
use crate::statement::r#loop;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for DoWhile<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let runs_once = self.condition.is_constant(&context.settings.version, false) && {
            context.record(|context| self.condition.analyze(context, &mut block_context.clone(), artifacts)).0?;

            artifacts.get_expression_type(self.condition).is_some_and(TUnion::is_always_falsy)
        };

        let mut loop_block_context = block_context.clone();
        loop_block_context.break_types.push(BreakContext::Loop(self.span()));
        loop_block_context.flags.set_inside_loop(block_context.flags.inside_loop() || !runs_once);

        let mut loop_scope = LoopScope::new(self.span(), block_context.locals.clone(), None);
        loop_scope.condition_always_false = runs_once;
        let mut mixed_variable_ids = vec![];
        for (variable_id, variable_type) in &loop_scope.parent_context_variables {
            if variable_type.is_mixed() {
                mixed_variable_ids.push(*variable_id);
            }
        }

        let span = self.span();
        let previous_loop_bounds = loop_block_context.loop_bounds;
        loop_block_context.loop_bounds = (span.start.offset, span.end.offset);

        let (mut inner_loop_block_context, loop_scope) = r#loop::analyze(
            context,
            std::slice::from_ref(self.statement),
            &[self.condition],
            Vec::new(),
            loop_scope,
            &mut loop_block_context,
            block_context,
            artifacts,
            true,
            true,
        )?;

        loop_block_context.loop_bounds = previous_loop_bounds;

        let mut while_clauses = get_formula(
            self.condition.span(),
            self.condition.span(),
            self.condition,
            context.get_assertion_context_from_block(block_context),
            artifacts,
            &context.settings.algebra_thresholds(),
            context.settings.formula_size_threshold,
        )
        .unwrap_or_else(|| {
            context.collector.report_with_code(
                IssueCode::ConditionIsTooComplex,
                Issue::warning("Loop condition is too complex for precise type analysis.")
                    .with_annotation(
                        Annotation::primary(self.condition.span())
                            .with_message("This `do-while` loop condition is too complex for the analyzer to fully understand"),
                    )
                    .with_annotation(
                        Annotation::secondary(self.statement.span())
                            .with_message("Type inference within the loop statement(s) may be inaccurate as a result"),
                    )
                    .with_note(
                        "To prevent performance issues, the analyzer limits the number of logical paths it explores for a single condition."
                    )
                    .with_note(
                        "Because this limit was exceeded, type assertions from the condition will not be applied, which can affect variable types on subsequent loop iterations."
                    )
                    .with_help(
                        "Consider refactoring this condition into a simpler expression or breaking it down into intermediate boolean variables before the loop.",
                    ),
            );

            vec![]
        });

        while_clauses = remove_clauses_with_mixed_variables(while_clauses, mixed_variable_ids, self.condition.span());
        if while_clauses.is_empty() {
            while_clauses.push(Clause::new(
                AssertionMap::default(),
                self.condition.span(),
                self.condition.span(),
                Some(true),
                None,
                None,
            ));
        }

        let clauses_to_simplify = {
            let mut c = block_context.clauses.iter().map(|v| (**v).clone()).collect::<Vec<_>>();
            c.extend(negate_or_synthesize(
                &while_clauses,
                self.condition,
                context.get_assertion_context_from_block(&inner_loop_block_context),
                artifacts,
                &context.settings.algebra_thresholds(),
                context.settings.formula_size_threshold,
            ));
            c
        };

        let (negated_while_types, _) = find_satisfying_assignments(
            saturate_clauses(&clauses_to_simplify, &context.settings.algebra_thresholds()).as_slice(),
            None,
            &mut WordSet::default(),
        );

        if !negated_while_types.is_empty() {
            reconcile_keyed_types(
                context,
                &negated_while_types,
                AssertionMap::default(),
                &mut inner_loop_block_context,
                &mut WordSet::default(),
                &WordSet::default(),
                &self.condition.span(),
                true,
                false,
            );
        }

        let infinite_loop = artifacts.get_expression_type(self.condition).is_some_and(TUnion::is_always_truthy);

        // The loop is left through the condition at the end of the body or after a `continue`, and
        // through each `break`: a variable leaves with the union of those.
        let mut exit_types = Vec::new();
        if loop_scope.final_actions.contains(ControlAction::Break) {
            let condition_is_reached = !infinite_loop
                && (loop_scope.body_end_is_reached || loop_scope.final_actions.contains(ControlAction::Continue));

            for (variable_id, break_type) in &loop_scope.possibly_redefined_loop_parent_variables {
                let exit_type = match inner_loop_block_context.locals.get(variable_id).filter(|_| condition_is_reached)
                {
                    Some(condition_type) => Rc::new(combine_union_types(
                        condition_type,
                        break_type,
                        context.codebase,
                        CombinerOptions::default(),
                    )),
                    None => Rc::clone(break_type),
                };

                inner_loop_block_context.locals.insert(*variable_id, Rc::clone(&exit_type));
                exit_types.push((*variable_id, exit_type));
            }
        }

        r#loop::inherit_loop_block_context(
            context,
            block_context,
            loop_block_context,
            inner_loop_block_context,
            loop_scope,
            /* always_enters_loop = */ true,
            infinite_loop,
        );

        for (variable_id, exit_type) in exit_types {
            if block_context.locals.contains_key(&variable_id) {
                block_context.locals.insert(variable_id, exit_type);
            }
        }

        Ok(())
    }
}
