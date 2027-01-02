use std::rc::Rc;

use foldhash::HashMap;

use mago_algebra::AssertionMap;
use mago_algebra::clause::Clause;
use mago_allocator::Arena;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combine_union_types_rc;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::union_comparator::can_expression_types_be_identical;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::union::TUnion;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Access;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Statement;
use mago_syntax::cst::Switch;
use mago_syntax::cst::SwitchCase;
use mago_syntax::cst::SwitchCaseSeparator;
use mago_syntax::cst::SwitchExpressionCase;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::CheckpointAction;
use crate::code::IssueCode;
use crate::common::synthetic::new_synthetic_disjunctive_equality;
use crate::common::synthetic::new_synthetic_equals;
use crate::common::synthetic::new_synthetic_or;
use crate::common::synthetic::new_synthetic_variable;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::BreakContext;
use crate::context::scope::case_scope::CaseScope;
use crate::context::scope::control_action::BreakType;
use crate::context::scope::control_action::ControlAction;
use crate::context::scope::control_action::ControlActionSet;
use crate::context::utils::inherit_branch_context_properties;
use crate::error::AnalysisError;
use crate::expression::binary::utils::is_always_identical_to;
use crate::formula::get_formula;
use crate::formula::negate_or_synthesize;
use crate::reconciler::reconcile_keyed_types;
use crate::resolver::function::get_builtin_get_class_or_gettype_call;
use crate::statement::analyze_statements;
use crate::utils::expression::get_cleared_members;
use crate::utils::expression::get_expression_id;
use crate::utils::expression::get_root_expression_id;
use crate::utils::misc::check_for_paradox;
use crate::utils::misc::unwrap_expression;
use crate::utils::symbol_existence::extract_function_constant_existence;

const SATURATED_CASE_LIMIT: usize = 200;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Switch<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        SwitchAnalyzer::new(context, block_context, artifacts).analyze(self)
    }
}

#[derive(Debug)]
struct SwitchAnalyzer<'anlyz, 'ctx, 'arena, A>
where
    A: Arena,
{
    context: &'anlyz mut Context<'ctx, 'arena, A>,
    block_context: &'anlyz mut BlockContext<'ctx>,
    artifacts: &'anlyz mut AnalysisArtifacts,
    running_else_context: BlockContext<'ctx>,
    new_locals: Option<WordMap<Rc<TUnion>>>,
    redefined_variables: Option<WordMap<Rc<TUnion>>>,
    possibly_redefined_variables: Option<WordMap<Rc<TUnion>>>,
    unset_variables: Option<WordSet>,
    possibly_unset_variables: WordSet,
    forgotten_members: WordSet,
    members_changed_by_conditions: WordSet,
    leftover_statement_groups: Vec<(Vec<Statement<'arena>>, bool)>,
    leftover_case_equality_expression: Option<Expression<'arena>>,
    default_falls_through: bool,
    has_fallthrough: bool,
    has_reachable_fallthrough: bool,
    negated_clauses: Vec<Clause>,
    new_assigned_variable_ids: WordMap<u32>,
    last_case_exit_type: ControlAction,
    case_exit_types: HashMap<usize, ControlAction>,
    case_actions: HashMap<usize, ControlActionSet>,
    reachable_case_statements: Vec<bool>,
    seen_case_condition_types: Vec<(Rc<TUnion>, Span)>,
    has_default_case: bool,
    has_always_matching_case: bool,
}

impl<'anlyz, 'ctx, 'arena, A> SwitchAnalyzer<'anlyz, 'ctx, 'arena, A>
where
    A: Arena,
{
    const SYNTHETIC_SWITCH_VAR_PREFIX: &'static str = "$-tmp-switch-";

    pub fn new(
        context: &'anlyz mut Context<'ctx, 'arena, A>,
        block_context: &'anlyz mut BlockContext<'ctx>,
        artifacts: &'anlyz mut AnalysisArtifacts,
    ) -> Self {
        let running_else_context = block_context.clone();
        Self {
            context,
            block_context,
            artifacts,
            running_else_context,
            new_locals: None,
            redefined_variables: None,
            possibly_redefined_variables: None,
            unset_variables: None,
            possibly_unset_variables: WordSet::default(),
            forgotten_members: WordSet::default(),
            members_changed_by_conditions: WordSet::default(),
            leftover_statement_groups: vec![],
            leftover_case_equality_expression: None,
            default_falls_through: false,
            has_fallthrough: false,
            has_reachable_fallthrough: false,
            negated_clauses: vec![],
            new_assigned_variable_ids: WordMap::default(),
            last_case_exit_type: ControlAction::Break,
            case_exit_types: HashMap::default(),
            case_actions: HashMap::default(),
            reachable_case_statements: vec![],
            seen_case_condition_types: vec![],
            has_default_case: false,
            has_always_matching_case: false,
        }
    }

    pub fn analyze(mut self, switch: &Switch<'arena>) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let was_inside_conditional = self.block_context.flags.inside_conditional();
        self.block_context.flags.set_inside_conditional(true);
        switch.expression.analyze(self.context, self.block_context, self.artifacts)?;
        self.block_context.flags.set_inside_conditional(was_inside_conditional);

        let subject_type = match self.artifacts.get_rc_expression_type(&switch.expression).cloned() {
            Some(t) => t,
            None => Rc::new(get_mixed()),
        };

        let (is_synthetic, subject_id, root_subject_id, subject_for_conditions) =
            self.get_subject_info(switch, &subject_type);

        let original_context = self.block_context.clone();
        self.running_else_context = original_context.clone();

        let cases = switch.body.cases();
        if cases.is_empty() {
            return Ok(());
        }

        let last_case_index = cases.len() - 1;
        self.reachable_case_statements = vec![false; cases.len()];
        for case in cases {
            if case.is_default() {
                self.has_default_case = true;
                break;
            }
        }

        for (i, case) in cases.iter().enumerate().rev() {
            self.update_case_exit_map(case, i);
        }

        let mut previous_empty_cases = vec![];

        let mut previously_matching_case = None;
        for (i, case) in cases.iter().enumerate() {
            let is_last = i == last_case_index;

            if let SwitchCase::Expression(switch_case) = case
                && case.statements().is_empty()
                && !is_last
            {
                previous_empty_cases.push(switch_case);
                continue;
            }

            self.artifacts.begin_expression_type_checkpoint();
            let result = self.analyze_case(
                switch,
                &subject_for_conditions,
                is_synthetic,
                subject_id,
                root_subject_id,
                case,
                &previous_empty_cases,
                &original_context,
                is_last,
                i,
                previously_matching_case,
            );
            self.artifacts.finish_expression_type_checkpoint(match &result {
                Ok((_, action)) => *action,
                Err(_) => CheckpointAction::Keep,
            });
            let (is_matching, _) = result?;

            if is_matching == Some(true) && !case.is_default() {
                previously_matching_case = Some(case.span());
            }

            previous_empty_cases.clear();
        }

        let mut fallthrough_exits = false;
        let mut all_options_exit = true;
        for case_index in (0..self.case_actions.len()).rev() {
            if !self.reachable_case_statements[case_index] {
                continue;
            }

            let Some(case_actions) = self.case_actions.get(&case_index) else {
                fallthrough_exits = false;
                all_options_exit = false;
                continue;
            };

            fallthrough_exits = !case_actions.is_empty()
                && case_actions.iter().all(|action| match action {
                    ControlAction::None => fallthrough_exits,
                    ControlAction::End
                    | ControlAction::Break
                    | ControlAction::BreakImmediateLoop
                    | ControlAction::Continue
                    | ControlAction::Return => true,
                    ControlAction::LeaveSwitch | ControlAction::BreakTargetSwitch => false,
                });
            all_options_exit &= fallthrough_exits;
        }
        let is_exhaustive = self.has_default_case
            || self.has_always_matching_case
            || self.running_else_context.locals.get(&subject_id).is_some_and(|t| t.is_never())
            || root_subject_id
                .as_ref()
                .is_some_and(|id| self.running_else_context.locals.get(id).is_some_and(|t| t.is_never()))
            || {
                let mut final_else_context = original_context.clone();
                let final_else_clauses: Vec<_> = final_else_context
                    .clauses
                    .iter()
                    .map(|c| (**c).clone())
                    .chain(self.negated_clauses.iter().cloned())
                    .collect();

                let mut final_else_referenced_ids = WordSet::default();
                let (reconcilable_types, _) = mago_algebra::find_satisfying_assignments(
                    &final_else_clauses,
                    None,
                    &mut final_else_referenced_ids,
                );

                if !reconcilable_types.is_empty() {
                    reconcile_keyed_types(
                        self.context,
                        &reconcilable_types,
                        AssertionMap::default(),
                        &mut final_else_context,
                        &mut WordSet::default(),
                        &final_else_referenced_ids,
                        &switch.span(),
                        false,
                        false,
                    );
                }

                final_else_context.locals.get(&subject_id).is_some_and(|t| t.is_never())
                    || reconcilable_types
                        .keys()
                        .any(|id| final_else_context.locals.get(id).is_some_and(|ty| ty.is_never()))
                    || root_subject_id
                        .as_ref()
                        .is_some_and(|id| final_else_context.locals.get(id).is_some_and(|t| t.is_never()))
            };

        if all_options_exit && !is_exhaustive {
            for (variable_id, variable_type) in &self.running_else_context.locals {
                if self.block_context.locals.get(variable_id).is_some_and(|existing| existing != variable_type) {
                    self.block_context.locals.insert(*variable_id, Rc::clone(variable_type));
                }
            }

            self.block_context.clauses.extend(self.negated_clauses.into_iter().map(Rc::new));
        }

        let mut possibly_redefined_vars = self.possibly_redefined_variables.unwrap_or_default();
        if let Some(new_locals) = self.new_locals {
            possibly_redefined_vars.retain(|k, _| !new_locals.contains_key(k));
            if is_exhaustive {
                let offset = switch.start_position().offset;
                self.new_assigned_variable_ids.extend(new_locals.keys().map(|variable_id| (*variable_id, offset)));
                self.block_context.locals.extend(new_locals);
            } else {
                for (var_id, var_type) in new_locals.into_iter().filter(|(var_id, _)| !var_id.is_access_path()) {
                    let mut var_type = Rc::unwrap_or_clone(var_type);
                    var_type.set_possibly_undefined(true, None);
                    self.block_context.locals.insert(var_id, Rc::new(var_type));
                    self.block_context.possibly_undefined_variable_ids.insert(var_id);
                }
            }
        }

        if let Some(redefined_vars) = self.redefined_variables {
            if is_exhaustive {
                let offset = switch.start_position().offset;
                self.new_assigned_variable_ids.extend(redefined_vars.keys().map(|variable_id| (*variable_id, offset)));
                possibly_redefined_vars.retain(|k, _| !redefined_vars.contains_key(k));
                self.block_context.locals.extend(redefined_vars.iter().map(|(k, v)| (*k, Rc::clone(v))));
            } else {
                for (var_id, var_type) in redefined_vars {
                    possibly_redefined_vars.insert(var_id, var_type);
                }
            }
        }

        for (var_id, var_type) in possibly_redefined_vars {
            if let Some(context_type) = self.block_context.locals.get(&var_id).cloned() {
                self.block_context.locals.insert(
                    var_id,
                    combine_union_types_rc(&var_type, &context_type, self.context.codebase, CombinerOptions::default()),
                );
            } else if !var_id.is_access_path() {
                let mut var_type = Rc::unwrap_or_clone(var_type);
                var_type.set_possibly_undefined(true, None);
                self.block_context.locals.insert(var_id, Rc::new(var_type));
                self.block_context.possibly_undefined_variable_ids.insert(var_id);
            }
        }

        let unset_variables = self.unset_variables.unwrap_or_default();
        for variable_id in self.possibly_unset_variables {
            if is_exhaustive && unset_variables.contains(&variable_id) {
                self.block_context.remove_variable(variable_id.as_bytes(), true, self.context);
            } else if let Some(variable_type) = self.block_context.locals.get_mut(&variable_id) {
                Rc::make_mut(variable_type).set_possibly_undefined(true, None);
                self.block_context.possibly_undefined_variable_ids.insert(variable_id);
            }
        }

        self.block_context.forget_members(self.context, self.forgotten_members);

        if is_exhaustive {
            self.artifacts.fully_matched_switch_offsets.insert(switch.start_position().offset);
        } else {
            self.artifacts.fully_matched_switch_offsets.remove(&switch.start_position().offset);
        }
        self.block_context.assigned_variable_ids.extend(self.new_assigned_variable_ids);
        self.block_context.flags.set_has_returned(all_options_exit && is_exhaustive);

        Ok(())
    }

    #[allow(clippy::unwrap_used)]
    pub(crate) fn analyze_case<'ast>(
        &mut self,
        switch: &Switch,
        switch_condition: &'ast Expression<'arena>,
        condition_is_synthetic: bool,
        switch_var_id: Word,
        root_subject_id: Option<Word>,
        switch_case: &'ast SwitchCase<'arena>,
        previous_empty_cases: &Vec<&'ast SwitchExpressionCase<'arena>>,
        original_block_context: &BlockContext<'ctx>,
        is_last: bool,
        case_index: usize,
        previously_matching_case: Option<Span>,
    ) -> Result<(Option<bool>, CheckpointAction), AnalysisError> {
        if self.context.settings.version.is_deprecated(Feature::SwitchSemicolonSeparators)
            && matches!(switch_case.separator(), SwitchCaseSeparator::SemiColon(_))
        {
            self.context.collector.report_with_code(
                IssueCode::DeprecatedFeature,
                Issue::warning("Deprecated switch case separator")
                    .with_annotation(
                        Annotation::primary(switch_case.separator().span())
                            .with_message("semicolon separators in switch cases are deprecated"),
                    )
                    .with_note("Using semicolon separators in switch cases is deprecated as of PHP 8.5.")
                    .with_help("Use colon separators (`:`) instead of semicolons (`;`) in switch cases."),
            );
        }

        if let Some(previously_matching_case_span) = previously_matching_case {
            if switch_case.is_default() {
                self.context.collector.report_with_code(
                    IssueCode::UnreachableSwitchDefault,
                    Issue::error("Unreachable default case")
                        .with_annotation(
                            Annotation::primary(switch_case.span()).with_message("this default case is unreachable"),
                        )
                        .with_annotation(
                            Annotation::secondary(previously_matching_case_span)
                                .with_message("this previous case always matches, making subsequent cases unreachable"),
                        )
                        .with_note("Because a previous case always matches the subject, this default case can never be reached.")
                        .with_help("Remove this default case or reorder the cases."),
                );
            } else {
                self.context.collector.report_with_code(
                    IssueCode::UnreachableSwitchCase,
                    Issue::error("Unreachable switch case")
                        .with_annotation(
                            Annotation::primary(switch_case.span()).with_message("this case is unreachable"),
                        )
                        .with_annotation(
                            Annotation::secondary(previously_matching_case_span)
                                .with_message("this previous case always matches, making subsequent cases unreachable"),
                        )
                        .with_note(
                            "Because a previous case always matches the subject, this case can never be reached.",
                        )
                        .with_help("Remove this case or reorder the cases to ensure it can be reached."),
                );
            }

            return Ok((Some(false), CheckpointAction::Keep));
        }

        let mut result = None;

        let case_actions = &self.case_actions[&case_index];
        let case_exit_type = self.case_exit_types[&case_index];

        let has_ending_statements = case_actions.len() == 1 && case_actions.contains(ControlAction::End);
        let has_leaving_statements =
            has_ending_statements || (!case_actions.is_empty() && !case_actions.contains(ControlAction::None));

        let mut case_block_context = original_block_context.clone();
        copy_condition_assignments(original_block_context, self.block_context, &mut case_block_context);
        let mut condition_assigned_variables = WordSet::default();

        let mut case_equality_expression = None;

        let original_subject_type =
            self.artifacts.get_rc_expression_type(switch_condition).cloned().unwrap_or(Rc::new(get_mixed()));

        let current_subject_type = self
            .running_else_context
            .locals
            .get(&switch_var_id)
            .cloned()
            .or_else(|| root_subject_id.and_then(|root_id| self.running_else_context.locals.get(&root_id).cloned()))
            .unwrap_or_else(|| Rc::clone(&original_subject_type));

        if condition_is_synthetic {
            self.artifacts.set_expression_type(switch_condition, (*current_subject_type).clone());
        }

        if switch_case.is_default() && current_subject_type.is_never() && !self.has_reachable_fallthrough {
            result = Some(false);

            self.context.collector.report_with_code(
                IssueCode::UnreachableSwitchDefault,
                Issue::error("Unreachable default case")
                    .with_annotation(
                        Annotation::primary(switch_case.span()).with_message("this default case is unreachable"),
                    )
                    .with_annotation(
                        Annotation::secondary(switch.expression.span())
                            .with_message("The switch subject's type has been fully exhausted by previous cases."),
                    )
                    .with_note("The switch subject's type has been fully exhausted by previous cases.")
                    .with_help("Remove this case or ensure that the switch subject's type can still match it."),
            );
        }

        let mut case_has_direct_entry = result != Some(false);
        let mut case_statements_are_reachable = self.has_reachable_fallthrough || case_has_direct_entry;

        if let Some(case_condition) = switch_case.expression() {
            let mut condition_context = None;
            let reads_variables = !matches!(
                unwrap_expression(case_condition),
                Expression::Literal(_)
                    | Expression::ConstantAccess(_)
                    | Expression::Access(Access::ClassConstant(_))
                    | Expression::MagicConstant(_)
            );
            if !self.negated_clauses.is_empty()
                && (original_subject_type.is_true()
                    || (reads_variables && self.negated_clauses.len() < SATURATED_CASE_LIMIT))
            {
                let mut negated_context = self.block_context.clone();
                let (assertions, active_assertions) = mago_algebra::find_satisfying_assignments_iter(
                    self.negated_clauses.iter(),
                    None,
                    &mut WordSet::default(),
                );

                reconcile_keyed_types(
                    self.context,
                    &assertions,
                    active_assertions,
                    &mut negated_context,
                    &mut WordSet::default(),
                    &WordSet::default(),
                    &case_condition.span(),
                    false,
                    false,
                );

                condition_context = Some(negated_context);
            }

            let locals_before_conditions = (reads_variables || !previous_empty_cases.is_empty())
                .then(|| condition_context.as_ref().unwrap_or(&*self.block_context).locals.clone());
            let mut changed_members = Vec::new();
            let mut has_non_duplicate_empty_case = false;
            for previous_empty_case in previous_empty_cases {
                let previous_context = condition_context.as_mut().unwrap_or(&mut *self.block_context);
                previous_empty_case.expression.analyze(self.context, previous_context, self.artifacts)?;
                if !self.check_for_duplicate_case_condition(previous_empty_case.expression, true) {
                    has_non_duplicate_empty_case = true;
                }

                if let Some(condition_type) = self.artifacts.get_rc_expression_type(previous_empty_case.expression)
                    && !case_can_match(self.context.codebase, original_subject_type.as_ref(), condition_type.as_ref())
                {
                    report_never_matching_switch_case(
                        self.context,
                        previous_empty_case.expression.span(),
                        condition_type,
                        switch.expression.span(),
                        &original_subject_type,
                    );
                }
            }

            if let Some(mut condition_context) = condition_context {
                case_condition.analyze(self.context, &mut condition_context, self.artifacts)?;
                condition_assigned_variables =
                    copy_condition_assignments(original_block_context, &condition_context, &mut case_block_context);
                copy_condition_assignments(original_block_context, &condition_context, self.block_context);
                if let Some(locals_before_conditions) = &locals_before_conditions {
                    changed_members = get_cleared_members(locals_before_conditions, &condition_context.locals);
                }
            } else {
                case_condition.analyze(self.context, self.block_context, self.artifacts)?;
                condition_assigned_variables =
                    copy_condition_assignments(original_block_context, self.block_context, &mut case_block_context);
                if let Some(locals_before_conditions) = &locals_before_conditions {
                    changed_members = get_cleared_members(locals_before_conditions, &self.block_context.locals);
                }
            }

            if !changed_members.is_empty() {
                self.negated_clauses
                    .retain(|clause| !clause.possibilities.keys().any(|id| changed_members.contains(id)));
                self.block_context.forget_members(self.context, changed_members.iter().copied());
                self.running_else_context.forget_members(self.context, changed_members.iter().copied());
                self.members_changed_by_conditions.extend(changed_members);
            }

            let has_alternate_entry = self.has_reachable_fallthrough || has_non_duplicate_empty_case;
            let condition_is_duplicate = self.check_for_duplicate_case_condition(
                case_condition,
                switch_case.statements().is_empty() || has_alternate_entry,
            );
            if condition_is_duplicate && !has_alternate_entry {
                result = Some(false);
            }

            if result.is_none()
                && let Some(condition_type) = self.artifacts.get_rc_expression_type(case_condition)
            {
                if (original_subject_type.is_true() && condition_type.is_always_falsy())
                    || !case_can_match(self.context.codebase, original_subject_type.as_ref(), condition_type.as_ref())
                {
                    result = Some(false);

                    report_never_matching_switch_case(
                        self.context,
                        case_condition.span(),
                        condition_type,
                        switch.expression.span(),
                        &original_subject_type,
                    );
                } else if current_subject_type.is_never() && !has_alternate_entry {
                    result = Some(false);

                    self.context.collector.report_with_code(
                        IssueCode::UnreachableSwitchCase,
                        Issue::error("Unreachable switch case")
                            .with_annotation(
                                Annotation::primary(switch_case.span()).with_message("this case is unreachable"),
                            )
                            .with_annotation(
                                Annotation::secondary(switch.expression.span()).with_message(
                                    "The switch subject's type has been fully exhausted by previous cases.",
                                ),
                            )
                            .with_note("The switch subject's type has been fully exhausted by previous cases.")
                            .with_help("Remove this case or ensure that the switch subject's type can still match it."),
                    );
                } else if (original_subject_type.is_true() && condition_type.is_always_truthy())
                    || is_always_identical_to(condition_type.as_ref(), original_subject_type.as_ref())
                {
                    result = Some(true);
                    self.has_always_matching_case = true;

                    if !is_last {
                        self.context.collector.report_with_code(
                            IssueCode::AlwaysMatchingSwitchCase,
                            Issue::error("This switch case will always match, making subsequent cases unreachable.")
                                .with_annotation(
                                    Annotation::primary(case_condition.span())
                                        .with_message("This case will always match the subject."),
                                )
                                .with_annotation(Annotation::secondary(switch.expression.span()).with_message(format!(
                                    "Switch subject has type `{}`.",
                                    original_subject_type.get_id()
                                )))
                                .with_note("All subsequent `case` and `default` statements are unreachable.")
                                .with_help(
                                    "Remove this case or rearrange the switch cases to ensure that this case is last.",
                                ),
                        );
                    }
                }
            }

            case_has_direct_entry = result != Some(false) && (!condition_is_duplicate || has_non_duplicate_empty_case);

            case_statements_are_reachable = has_alternate_entry || result != Some(false);

            case_equality_expression = Some(if !previous_empty_cases.is_empty() {
                new_synthetic_disjunctive_equality(
                    self.context.arena,
                    switch_condition,
                    case_condition,
                    previous_empty_cases.iter().map(|c| c.expression).collect::<Vec<_>>(),
                )
            } else if original_subject_type.is_true() {
                case_condition.clone()
            } else {
                new_synthetic_equals(self.context.arena, switch_condition, case_condition)
            });
        } else if result.is_none() {
            result = Some(true);
        }

        self.reachable_case_statements[case_index] = case_statements_are_reachable;

        if !has_leaving_statements && !is_last {
            if let Some(case_equality_expression) = case_equality_expression {
                self.leftover_case_equality_expression =
                    Some(if let Some(leftover_case_equality_expr) = &self.leftover_case_equality_expression {
                        new_synthetic_or(self.context.arena, leftover_case_equality_expr, &case_equality_expression)
                    } else {
                        case_equality_expression
                    });
            } else {
                self.default_falls_through = true;
            }

            self.has_fallthrough = true;
            self.has_reachable_fallthrough = case_statements_are_reachable;
            self.leftover_statement_groups.push((switch_case.statements().to_vec(), case_has_direct_entry));
            return Ok((result, CheckpointAction::Rollback));
        }

        let any_value_enters = std::mem::take(&mut self.default_falls_through) || switch_case.is_default();
        if let Some(leftover_case_equality_expr) = self.leftover_case_equality_expression.take() {
            case_equality_expression = Some(match &case_equality_expression {
                Some(expression) => new_synthetic_or(self.context.arena, &leftover_case_equality_expr, expression),
                None => leftover_case_equality_expr,
            });
        }

        case_block_context.break_types.push(BreakContext::Switch(switch.span()));
        if !self.has_fallthrough {
            self.leftover_statement_groups.clear();
        }

        let assertion_context = self.context.get_assertion_context_from_block(self.block_context);
        let case_clauses = if let Some(case_equality_expr) = &case_equality_expression {
            let span = if let Some(case_condition) = switch_case.expression() {
                case_condition.span()
            } else {
                switch_case.span()
            };

            // todo: complexity!!
            get_formula(
                span,
                span,
                case_equality_expr,
                assertion_context,
                self.artifacts,
                &self.context.settings.algebra_thresholds(),
                self.context.settings.formula_size_threshold,
            )
            .unwrap_or_default()
        } else {
            vec![]
        };

        let mut entry_clauses = if !self.negated_clauses.is_empty() && self.negated_clauses.len() < SATURATED_CASE_LIMIT
        {
            mago_algebra::saturate_shared_clauses(
                original_block_context.clauses.iter().cloned().chain(self.negated_clauses.iter().cloned().map(Rc::new)),
                &self.context.settings.algebra_thresholds(),
            )
        } else {
            original_block_context.clauses.clone()
        };

        // What the earlier cases said about a variable no longer holds once this condition reassigns it.
        if !condition_assigned_variables.is_empty() {
            self.negated_clauses.retain(|clause| {
                !clause.possibilities.keys().any(|variable_id| condition_assigned_variables.contains(variable_id))
            });
            entry_clauses.retain(|clause| {
                !clause.possibilities.keys().any(|variable_id| condition_assigned_variables.contains(variable_id))
            });
        }

        if !self.members_changed_by_conditions.is_empty() {
            let changed_members = &self.members_changed_by_conditions;
            case_block_context.locals.retain(|id, _| !changed_members.contains(id));
            entry_clauses.retain(|clause| !clause.possibilities.keys().any(|id| changed_members.contains(id)));
        }

        case_block_context.clauses = if case_clauses.is_empty() {
            entry_clauses
        } else if !any_value_enters && let Some(case_condition) = switch_case.expression() {
            check_for_paradox(
                &mut self.context.collector,
                &entry_clauses,
                &case_clauses,
                case_condition.span(),
                &self.context.settings.algebra_thresholds(),
                false,
                false,
            );

            entry_clauses.extend(case_clauses.iter().cloned().map(Rc::new));

            if entry_clauses.len() < SATURATED_CASE_LIMIT {
                mago_algebra::saturate_shared_clauses(entry_clauses, &self.context.settings.algebra_thresholds())
            } else {
                entry_clauses
            }
        } else {
            entry_clauses
        };

        let (reconcilable_if_types, _) = mago_algebra::find_satisfying_assignments_iter(
            case_block_context.clauses.iter().map(Rc::as_ref),
            None,
            &mut WordSet::default(),
        );

        if !reconcilable_if_types.is_empty() {
            let mut changed_var_ids = WordSet::default();

            reconcile_keyed_types(
                self.context,
                &reconcilable_if_types,
                AssertionMap::default(),
                &mut case_block_context,
                &mut changed_var_ids,
                &if any_value_enters { WordSet::default() } else { WordSet::from_iter([switch_var_id]) },
                &switch_case.span(),
                true,
                false,
            );

            for (var_id, _) in reconcilable_if_types {
                case_block_context.variables_possibly_in_scope.insert(var_id);
            }

            if !changed_var_ids.is_empty() {
                case_block_context.clauses =
                    BlockContext::partition_unreconciled_clauses(&case_block_context.clauses, &changed_var_ids).0;
            }
        }

        if let Some(case_condition) = switch_case.expression() {
            extract_function_constant_existence(case_condition, self.artifacts, &mut case_block_context, false);
        }

        if !case_clauses.is_empty()
            && let Some(case_equality_expr) = &case_equality_expression
        {
            let assertion_context = self.context.get_assertion_context_from_block(self.block_context);

            let new_negated = negate_or_synthesize(
                &case_clauses,
                case_equality_expr,
                assertion_context,
                self.artifacts,
                &self.context.settings.algebra_thresholds(),
                self.context.settings.formula_size_threshold,
            );
            self.negated_clauses.extend(new_negated.clone());

            if !new_negated.is_empty() {
                let mut else_referenced_ids = WordSet::default();
                let (reconcilable_else_types, _) =
                    mago_algebra::find_satisfying_assignments(&new_negated, None, &mut else_referenced_ids);

                if !reconcilable_else_types.is_empty() {
                    reconcile_keyed_types(
                        self.context,
                        &reconcilable_else_types,
                        AssertionMap::default(),
                        &mut self.running_else_context,
                        &mut WordSet::default(),
                        &else_referenced_ids,
                        &switch_case.span(),
                        false,
                        false,
                    );
                }
            }
        }

        self.artifacts.case_scopes.push(CaseScope::new());

        if self.has_fallthrough {
            self.has_fallthrough = false;

            let merge_direct_entry = |case_block_context: &mut BlockContext<'ctx>, codebase| {
                for (var_id, current_type) in &mut case_block_context.locals {
                    if let Some(original_type) = original_block_context.locals.get(var_id) {
                        if current_type != original_type {
                            *current_type = Rc::new(combine_union_types(
                                current_type,
                                original_type,
                                codebase,
                                CombinerOptions::default(),
                            ));
                        }
                    } else {
                        Rc::make_mut(current_type).set_possibly_undefined(true, None);
                        case_block_context.possibly_undefined_variable_ids.insert(*var_id);
                    }
                }
            };

            for (index, (leftover_statements, has_direct_entry)) in
                std::mem::take(&mut self.leftover_statement_groups).into_iter().enumerate()
            {
                if has_direct_entry {
                    case_block_context.flags.set_has_returned(false);
                    if index > 0 {
                        merge_direct_entry(&mut case_block_context, self.context.codebase);
                    }
                }

                analyze_statements(&leftover_statements, self.context, &mut case_block_context, self.artifacts)?;
            }

            if case_has_direct_entry {
                case_block_context.flags.set_has_returned(false);
                merge_direct_entry(&mut case_block_context, self.context.codebase);
            }

            analyze_statements(switch_case.statements(), self.context, &mut case_block_context, self.artifacts)?;
        } else {
            analyze_statements(switch_case.statements(), self.context, &mut case_block_context, self.artifacts)?;
        }
        self.has_reachable_fallthrough = false;

        let Some(case_scope) = self.artifacts.case_scopes.pop() else {
            return Ok((result, CheckpointAction::Keep));
        };

        let case_exit_type = if case_block_context.control_actions.contains(ControlAction::End) {
            self.case_exit_types.insert(case_index, ControlAction::Return);

            ControlAction::Return
        } else {
            case_exit_type
        };

        if !matches!(case_exit_type, ControlAction::Return) {
            self.handle_non_returning_case(&case_block_context, original_block_context, case_exit_type);
        }

        inherit_branch_context_properties(self.context, self.block_context, &case_block_context);

        if let Some(members) = &case_scope.members_at_every_break {
            self.forgotten_members.extend(
                self.block_context.locals.keys().filter(|id| id.is_access_path() && !members.contains(*id)).copied(),
            );
        }

        if let Some(break_vars) = &case_scope.break_vars {
            if let Some(ref mut possibly_redefined_var_ids) = self.possibly_redefined_variables {
                for (var_id, var_type) in break_vars {
                    possibly_redefined_var_ids.insert(
                        *var_id,
                        match possibly_redefined_var_ids.get(var_id) {
                            Some(possibly_redefined_var_type) => combine_union_types_rc(
                                var_type,
                                possibly_redefined_var_type,
                                self.context.codebase,
                                CombinerOptions::default(),
                            ),
                            None => Rc::clone(var_type),
                        },
                    );
                }
            } else {
                self.possibly_redefined_variables = Some(
                    break_vars
                        .iter()
                        .filter(|(var_id, _)| self.block_context.locals.contains_key(*var_id))
                        .map(|(k, v)| (*k, Rc::clone(v)))
                        .collect(),
                );
            }

            if let Some(ref mut new_locals) = self.new_locals {
                let var_ids: Vec<_> = new_locals.keys().copied().collect();
                for var_id in var_ids {
                    if let Some(break_var_type) = break_vars.get(&var_id) {
                        if case_block_context.locals.contains_key(&var_id) {
                            let var_type = new_locals.get(&var_id).unwrap();
                            let combined = Rc::new(combine_union_types(
                                break_var_type,
                                var_type,
                                self.context.codebase,
                                CombinerOptions::default(),
                            ));
                            new_locals.insert(var_id, combined);
                        } else {
                            new_locals.remove(&var_id);
                        }
                    } else {
                        new_locals.remove(&var_id);
                    }
                }
            }

            if let Some(ref mut redefined_vars) = self.redefined_variables {
                let var_ids: Vec<_> = redefined_vars.keys().copied().collect();
                for var_id in var_ids {
                    if let Some(break_var_type) = break_vars.get(&var_id) {
                        let var_type = redefined_vars.get(&var_id).unwrap();
                        let combined = Rc::new(combine_union_types(
                            break_var_type,
                            var_type,
                            self.context.codebase,
                            CombinerOptions::default(),
                        ));
                        redefined_vars.insert(var_id, combined);
                    } else {
                        redefined_vars.remove(&var_id);
                    }
                }
            }
        }

        Ok((result, CheckpointAction::Merge))
    }

    fn check_for_duplicate_case_condition(
        &mut self,
        condition: &Expression<'arena>,
        statements_are_reachable: bool,
    ) -> bool {
        let Some(condition_type) = self.artifacts.get_rc_expression_type(condition).cloned() else {
            return false;
        };

        if !is_always_identical_to(&condition_type, &condition_type) {
            return false;
        }

        let duplicate_span = self
            .seen_case_condition_types
            .iter()
            .find_map(|(seen_type, span)| is_always_identical_to(seen_type, &condition_type).then_some(*span));

        if let Some(first_span) = duplicate_span {
            if statements_are_reachable {
                self.context.collector.report_with_code(
                    IssueCode::DuplicateSwitchCase,
                    Issue::warning("Duplicate switch case")
                        .with_annotation(
                            Annotation::primary(condition.span())
                                .with_message("this case condition duplicates an earlier one"),
                        )
                        .with_annotation(
                            Annotation::secondary(first_span).with_message("the same case value first appears here"),
                        )
                        .with_note(
                            "This label cannot be selected independently, but its statements remain reachable through another case.",
                        )
                        .with_help("Remove the duplicate case label while preserving its reachable statements."),
                );
            } else {
                self.context.collector.report_with_code(
                    IssueCode::UnreachableSwitchCase,
                    Issue::error("Unreachable switch case")
                        .with_annotation(
                            Annotation::primary(condition.span()).with_message("this case can never be entered"),
                        )
                        .with_annotation(
                            Annotation::secondary(first_span).with_message("an earlier case has the same value"),
                        )
                        .with_note(
                            "The earlier identical case is tested first, and control cannot fall through to these statements.",
                        )
                        .with_help("Remove this unreachable case and its statements."),
                );
            }

            true
        } else {
            self.seen_case_condition_types.push((condition_type, condition.span()));
            false
        }
    }

    fn handle_non_returning_case(
        &mut self,
        case_block_context: &BlockContext<'ctx>,
        original_block_context: &BlockContext<'ctx>,
        case_exit_type: ControlAction,
    ) {
        if matches!(case_exit_type, ControlAction::Continue) {
            return;
        }

        self.block_context.merge_references(case_block_context);
        self.block_context
            .possibly_assigned_variable_ids
            .extend(case_block_context.possibly_assigned_variable_ids.iter().copied());

        let mut removed_var_ids = WordSet::default();
        let case_redefined_vars =
            case_block_context.get_redefined_locals(&original_block_context.locals, false, &mut removed_var_ids);

        self.forgotten_members.extend(removed_var_ids.iter().copied().filter(|id| id.is_access_path()));
        removed_var_ids.retain(|id| {
            !id.as_bytes().iter().any(|byte| matches!(byte, b'[' | b'-' | b':'))
                && self.block_context.locals.contains_key(id)
        });
        self.possibly_unset_variables.extend(
            removed_var_ids
                .iter()
                .copied()
                .chain(case_block_context.get_newly_possibly_undefined_variables(original_block_context)),
        );
        match &mut self.unset_variables {
            Some(unset_variables) => unset_variables.retain(|id| removed_var_ids.contains(id)),
            None => self.unset_variables = Some(removed_var_ids),
        }

        if let Some(possibly_redefined_var_ids) = &mut self.possibly_redefined_variables {
            for (var_id, var_type) in &case_redefined_vars {
                possibly_redefined_var_ids.insert(
                    *var_id,
                    match possibly_redefined_var_ids.get(var_id) {
                        Some(possibly_redefined_var_type) => Rc::new(combine_union_types(
                            var_type,
                            possibly_redefined_var_type,
                            self.context.codebase,
                            CombinerOptions::default(),
                        )),
                        None => Rc::clone(var_type),
                    },
                );
            }
        } else {
            self.possibly_redefined_variables = Some(
                case_redefined_vars
                    .clone()
                    .into_iter()
                    .filter(|(var_id, _)| self.block_context.locals.contains_key(var_id))
                    .collect(),
            );
        }

        if let Some(redefined_vars) = &mut self.redefined_variables {
            let var_ids: Vec<_> = redefined_vars.keys().copied().collect();
            for var_id in var_ids {
                if let Some(break_var_type) = case_redefined_vars.get(&var_id) {
                    let Some(var_type) = redefined_vars.get(&var_id) else {
                        panic!("invariant: redefined_vars must contain var_id collected from its own keys");
                    };
                    let combined = Rc::new(combine_union_types(
                        break_var_type,
                        var_type,
                        self.context.codebase,
                        CombinerOptions::default(),
                    ));
                    redefined_vars.insert(var_id, combined);
                } else {
                    redefined_vars.remove(&var_id);
                }
            }
        } else {
            self.redefined_variables = Some(case_redefined_vars);
        }

        if let Some(new_locals) = &mut self.new_locals {
            let var_ids: Vec<_> = new_locals.keys().copied().collect();
            for var_id in var_ids {
                if let Some(existing_var_type) = case_block_context.locals.get(&var_id) {
                    let Some(var_type) = new_locals.get(&var_id) else {
                        panic!("invariant: new_locals must contain var_id collected from its own keys");
                    };
                    let combined = Rc::new(combine_union_types(
                        existing_var_type,
                        var_type,
                        self.context.codebase,
                        CombinerOptions::default(),
                    ));
                    new_locals.insert(var_id, combined);
                } else {
                    new_locals.remove(&var_id);
                }
            }
        } else {
            self.new_locals = Some(
                case_block_context
                    .locals
                    .clone()
                    .into_iter()
                    .filter(|(k, _)| !self.block_context.locals.contains_key(k))
                    .collect(),
            );
        }
    }

    fn get_subject_info(
        &mut self,
        switch: &Switch<'arena>,
        subject_type: &Rc<TUnion>,
    ) -> (bool, Word, Option<Word>, Expression<'arena>) {
        if let Some(id) = get_expression_id(
            switch.expression,
            self.block_context.scope.get_class_like_name(),
            self.context.resolved_names,
            Some(self.context.codebase),
        ) {
            return (false, id, get_root_expression_id(switch.expression), switch.expression.clone());
        }

        let subject_id_str = format!("{}{}", Self::SYNTHETIC_SWITCH_VAR_PREFIX, switch.expression.span().start.offset);
        let subject_id = mago_word::word(&subject_id_str);
        self.block_context.locals.insert(subject_id, Rc::clone(subject_type));

        if let Some((_, argument)) =
            get_builtin_get_class_or_gettype_call(switch.expression, self.context.resolved_names, self.context.codebase)
        {
            let argument_id = get_expression_id(
                argument,
                self.block_context.scope.get_class_like_name(),
                self.context.resolved_names,
                Some(self.context.codebase),
            );

            (true, subject_id, argument_id, switch.expression.clone())
        } else {
            let subject_for_conditions =
                new_synthetic_variable(self.context.arena, subject_id_str.as_bytes(), switch.expression.span());

            (true, subject_id, None, subject_for_conditions)
        }
    }

    fn update_case_exit_map(&mut self, case: &SwitchCase, case_index: usize) {
        let mut break_types = self
            .block_context
            .break_types
            .iter()
            .map(|break_context| if break_context.is_switch() { BreakType::Switch } else { BreakType::Loop })
            .collect::<Vec<_>>();
        break_types.push(BreakType::Switch);

        let actions_set = ControlAction::from_switch_case_statements(
            case.statements().iter().collect(),
            break_types,
            Some(self.artifacts),
            true,
        );

        let effective_action = if actions_set.contains(ControlAction::None)
            && matches!(self.last_case_exit_type, ControlAction::Return)
            && !actions_set.contains(ControlAction::LeaveSwitch)
            && !actions_set.contains(ControlAction::Break)
            && !actions_set.contains(ControlAction::BreakImmediateLoop)
            && !actions_set.contains(ControlAction::Continue)
        {
            Some(ControlAction::Return)
        } else {
            Self::get_last_action(&actions_set)
        };

        if let Some(action) = effective_action {
            self.last_case_exit_type = action;
        }

        self.case_exit_types.insert(case_index, self.last_case_exit_type);
        self.case_actions.insert(case_index, actions_set);
    }

    fn get_last_action(case_actions: &ControlActionSet) -> Option<ControlAction> {
        if case_actions.len() == 1 && case_actions.contains(ControlAction::BreakImmediateLoop) {
            return Some(ControlAction::BreakImmediateLoop);
        }

        if case_actions.len() == 1 && case_actions.contains(ControlAction::Break) {
            return Some(ControlAction::Break);
        }

        match (
            case_actions.len(),
            case_actions.contains(ControlAction::None),
            case_actions.contains(ControlAction::End),
            case_actions.contains(ControlAction::Continue),
            case_actions.contains(ControlAction::LeaveSwitch),
        ) {
            (1, false, true, _, _) => Some(ControlAction::Return),
            (1, false, _, true, _) => Some(ControlAction::Continue),
            (_, false, _, _, true) => Some(ControlAction::Break),
            (len, true, _, _, _) if len > 1 => Some(ControlAction::Break),
            _ => None,
        }
    }
}

/// The body of a case runs after its condition, so it sees the variables the condition assigns.
fn copy_condition_assignments<'ctx>(
    original_context: &BlockContext<'ctx>,
    condition_context: &BlockContext<'ctx>,
    case_context: &mut BlockContext<'ctx>,
) -> WordSet {
    let mut assigned_variables = WordSet::default();
    for (variable_id, variable_type) in &condition_context.locals {
        let Some(offset) = condition_context.assigned_variable_ids.get(variable_id) else {
            continue;
        };

        if original_context.assigned_variable_ids.get(variable_id) != Some(offset) {
            case_context.locals.insert(*variable_id, Rc::clone(variable_type));
            case_context.assigned_variable_ids.insert(*variable_id, *offset);
            assigned_variables.insert(*variable_id);
        }
    }

    assigned_variables
}

/// Whether `switch` can enter a case: the subject loosely equals the condition, where `null` also equals `0`,
/// `0.0`, `''`, `false` and `[]`.
fn case_can_match(codebase: &CodebaseMetadata, subject: &TUnion, condition: &TUnion) -> bool {
    let loosely_null = |union: &TUnion| {
        union.types.iter().any(|atomic| match atomic {
            TAtomic::Null => true,
            TAtomic::Scalar(TScalar::Integer(integer)) => integer.contains(TInteger::Literal(0)),
            TAtomic::Scalar(TScalar::Float(float)) => float.contains(TFloat::literal(0.0)),
            TAtomic::Scalar(TScalar::Bool(boolean)) => boolean.value != Some(true),
            TAtomic::Scalar(TScalar::String(string)) => !string.is_non_empty(),
            TAtomic::Array(array) => !array.is_non_empty(),
            _ => false,
        })
    };

    let equals_as_bool = |left: &TUnion, right: &TUnion| {
        left.types.iter().any(|atomic| {
            matches!(atomic, TAtomic::Scalar(TScalar::Bool(boolean))
                if (boolean.value != Some(false) && !right.is_always_falsy())
                    || (boolean.value != Some(true) && !right.is_always_truthy()))
        })
    };

    can_expression_types_be_identical(codebase, subject, condition, false, true)
        || (subject.is_null() && loosely_null(condition))
        || (condition.is_null() && loosely_null(subject))
        || equals_as_bool(subject, condition)
        || equals_as_bool(condition, subject)
}

fn report_never_matching_switch_case<A>(
    context: &mut Context<'_, '_, A>,
    condition_span: Span,
    condition_type: &TUnion,
    subject_span: Span,
    subject_type: &TUnion,
) where
    A: Arena,
{
    context.collector.report_with_code(
        IssueCode::NeverMatchingSwitchCase,
        Issue::error("Switch case condition will never match")
            .with_annotation(Annotation::primary(condition_span).with_message(format!(
                "This case with type `{}` will never match the subject type.",
                condition_type.get_id()
            )))
            .with_annotation(
                Annotation::secondary(subject_span)
                    .with_message(format!("Switch subject has type `{}`.", subject_type.get_id())),
            )
            .with_note("This case condition will never match the switch subject's type.")
            .with_help("Remove this case or ensure that the switch subject's type can still match it."),
    );
}
