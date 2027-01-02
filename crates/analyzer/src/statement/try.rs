use mago_allocator::Arena;
use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use foldhash::HashSet;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::word;

use mago_codex::ttype;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::AssignmentOperator;
use mago_syntax::cst::Block;
use mago_syntax::cst::Expression;
use mago_syntax::cst::ExpressionStatement;
use mago_syntax::cst::Hint;
use mago_syntax::cst::Node;
use mago_syntax::cst::Statement;
use mago_syntax::cst::Try;
use mago_syntax::cst::TryFinallyClause;
use mago_syntax::cst::Variable;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::CheckpointAction;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::PossiblyThrownGenericException;
use crate::context::scope::control_action::ControlAction;
use crate::context::scope::control_action::ControlActionSet;
use crate::context::scope::finally_scope::FinallyScope;
use crate::context::scope::loop_scope::LoopScope;
use crate::context::utils::inherit_branch_context_properties;
use crate::context::utils::inherit_branch_effects;
use crate::context::utils::is_plain_variable_id;
use crate::error::AnalysisError;
use crate::statement::analyze_statements;
use crate::statement::r#loop::record_jump;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Try<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let mut catch_actions = vec![];
        let mut all_catches_leave = !self.catch_clauses.is_empty();

        for catch_clause in &self.catch_clauses {
            let actions = ControlAction::from_statements(
                catch_clause.block.statements.iter().collect::<Vec<_>>(),
                vec![],
                Some(artifacts),
                true,
            );

            all_catches_leave = all_catches_leave && !actions.contains(ControlAction::None);
            catch_actions.push(actions);
        }

        let pre_try_clauses =
            (!all_catches_leave && !self.catch_clauses.is_empty()).then(|| block_context.clauses.clone());

        let existing_thrown_exceptions = std::mem::take(&mut block_context.possibly_thrown_exceptions);
        let existing_thrown_generic_exceptions = std::mem::take(&mut block_context.possibly_thrown_generic_exceptions);
        let existing_too_wide_thrown_exceptions =
            std::mem::take(&mut block_context.possibly_thrown_exceptions_for_too_wide);
        let existing_too_wide_thrown_generic_exceptions =
            std::mem::take(&mut block_context.possibly_thrown_generic_exceptions_for_too_wide);
        let old_block_context_locals = block_context.locals.clone();
        let entry_clauses = self.finally_clause.is_some().then(|| block_context.clauses.clone());
        let loop_final_actions = artifacts.loop_scope.as_ref().map(snapshot_loop_final_actions);
        let forget_log = Rc::new(RefCell::new(WordSet::default()));
        block_context.forget_logs.push(Rc::clone(&forget_log));
        let mut try_block_context = block_context.clone();

        if self.finally_clause.is_some() {
            let entry_locals = block_context
                .locals
                .iter()
                .filter(|(variable_id, _)| {
                    !variable_id.as_bytes().iter().any(|byte| matches!(byte, b'[' | b'-' | b':'))
                })
                .map(|(variable_id, variable_type)| (*variable_id, Rc::clone(variable_type)))
                .collect();

            try_block_context.finally_scope = Some(Rc::new(RefCell::new(FinallyScope {
                locals: entry_locals,
                break_depth: block_context.break_types.len(),
                jumps: Vec::new(),
                constructor_returns: Vec::new(),
            })));
        }

        let assigned_variable_ids = std::mem::take(&mut block_context.assigned_variable_ids);

        let outer_finally_scope = if self.finally_clause.is_some() {
            Some(std::mem::replace(&mut block_context.finally_scope, try_block_context.finally_scope.clone()))
        } else {
            None
        };

        let catch_scope = (!self.catch_clauses.is_empty()).then(|| Rc::new(RefCell::new(FinallyScope::new())));
        let outer_catch_scope = catch_scope.as_ref().map(|scope| block_context.catch_scope.replace(Rc::clone(scope)));

        let was_inside_try = block_context.flags.inside_try();
        block_context.flags.set_inside_try(true);
        let mut exception_entry_locals: WordMap<Vec<WordSet>> = WordMap::default();
        let mut generic_exception_entry_locals: Vec<(PossiblyThrownGenericException, WordSet)> = Vec::new();
        if self.catch_clauses.is_empty()
            || (!context.settings.check_throws && !context.settings.find_overly_wide_throw_types)
        {
            analyze_statements(self.block.statements.as_slice(), context, block_context, artifacts)?;
        } else {
            for statement in &self.block.statements {
                let definitely_defined_locals = block_context
                    .assigned_variable_ids
                    .keys()
                    .filter_map(|variable_id| {
                        block_context.locals.get(variable_id).and_then(|variable_type| {
                            (!variable_type.possibly_undefined() && !variable_type.possibly_undefined_from_try())
                                .then_some(*variable_id)
                        })
                    })
                    .collect::<WordSet>();
                let mut thrown_generic_exceptions = block_context.possibly_thrown_generic_exceptions.clone();
                thrown_generic_exceptions
                    .extend(block_context.possibly_thrown_generic_exceptions_for_too_wide.iter().cloned());

                let mut thrown_exception_counts = WordMap::default();
                for (exception, spans) in block_context
                    .possibly_thrown_exceptions
                    .iter()
                    .chain(block_context.possibly_thrown_exceptions_for_too_wide.iter())
                {
                    *thrown_exception_counts.entry(*exception).or_insert(0) += spans.len();
                }

                analyze_statements(std::slice::from_ref(statement), context, block_context, artifacts)?;

                let mut newly_thrown_exceptions = WordSet::default();
                for (exception, _) in block_context
                    .possibly_thrown_exceptions
                    .iter()
                    .chain(block_context.possibly_thrown_exceptions_for_too_wide.iter())
                {
                    if !newly_thrown_exceptions.insert(*exception) {
                        continue;
                    }

                    let total_span_count = block_context
                        .possibly_thrown_exceptions
                        .get(exception)
                        .map_or(0, HashSet::len)
                        + block_context.possibly_thrown_exceptions_for_too_wide.get(exception).map_or(0, HashSet::len);

                    if total_span_count > thrown_exception_counts.get(exception).copied().unwrap_or_default() {
                        exception_entry_locals.entry(*exception).or_default().push(definitely_defined_locals.clone());
                    }
                }

                let current_generic_exceptions = block_context
                    .possibly_thrown_generic_exceptions
                    .iter()
                    .chain(block_context.possibly_thrown_generic_exceptions_for_too_wide.iter());
                for thrown_generic in current_generic_exceptions {
                    if !thrown_generic_exceptions.contains(thrown_generic) {
                        generic_exception_entry_locals
                            .push((thrown_generic.clone(), definitely_defined_locals.clone()));
                    }
                }
            }
        }
        block_context.flags.set_inside_try(was_inside_try);
        if let Some(outer_finally_scope) = outer_finally_scope {
            block_context.finally_scope = outer_finally_scope;
        }

        if let Some(outer_catch_scope) = outer_catch_scope {
            block_context.catch_scope = outer_catch_scope;
        }

        if !self.catch_clauses.is_empty() {
            block_context.flags.set_has_returned(false);
            if !all_catches_leave {
                block_context.merge_references(&try_block_context);
            }
        }

        let try_block_control_actions = ControlAction::from_statements(
            self.block.statements.iter().collect::<Vec<_>>(),
            vec![],
            Some(artifacts),
            true,
        );

        let newly_assigned_variable_ids = std::mem::take(&mut block_context.assigned_variable_ids);
        block_context.assigned_variable_ids.extend(assigned_variable_ids);
        block_context.assigned_variable_ids.extend(newly_assigned_variable_ids.iter().map(|(v, u)| (*v, *u)));

        let mut definitely_defined: WordSet = block_context
            .locals
            .keys()
            .copied()
            .filter(|variable_id| block_context.is_definitely_defined(*variable_id))
            .collect();
        let post_try_locals = std::mem::take(&mut block_context.locals);

        let invalidated_during_try: Vec<Word> = old_block_context_locals
            .keys()
            .copied()
            .filter(|variable_id| !post_try_locals.contains_key(variable_id))
            .collect();

        for variable_id in &invalidated_during_try {
            try_block_context.locals.remove(variable_id);
        }

        for (variable_id, variable_type) in post_try_locals {
            match try_block_context.locals.entry(variable_id) {
                Entry::Occupied(mut occupied_entry) => {
                    let combined_type = ttype::combine_union_types(
                        occupied_entry.get(),
                        variable_type.as_ref(),
                        context.codebase,
                        CombinerOptions::default(),
                    );

                    occupied_entry.insert(Rc::new(combined_type));

                    block_context.locals.insert(variable_id, variable_type);
                }
                Entry::Vacant(vacant_entry) => {
                    let mut possibly_undefined_type = (*variable_type).clone();
                    possibly_undefined_type.set_possibly_undefined(true, Some(true));

                    vacant_entry.insert(variable_type);
                    block_context.locals.insert(variable_id, Rc::new(possibly_undefined_type));
                }
            }
        }

        if let Some(try_scope) = &try_block_context.finally_scope {
            let mut mutable_try_scope = try_scope.borrow_mut();

            for (variable_id, variable_type) in &try_block_context.locals {
                if let Some(existing_type) = mutable_try_scope.locals.get_mut(variable_id) {
                    let combined_type = ttype::combine_union_types(
                        existing_type,
                        variable_type.as_ref(),
                        context.codebase,
                        CombinerOptions::default(),
                    );

                    *existing_type = Rc::new(combined_type);
                } else {
                    let mut var_type = (**variable_type).clone();
                    if !old_block_context_locals.contains_key(variable_id) {
                        var_type.set_possibly_undefined(true, Some(true));
                    }
                    mutable_try_scope.locals.insert(*variable_id, Rc::new(var_type));
                }
            }
        }

        try_block_context.possibly_thrown_exceptions = block_context.possibly_thrown_exceptions.clone();
        try_block_context.possibly_thrown_generic_exceptions = block_context.possibly_thrown_generic_exceptions.clone();
        try_block_context.possibly_thrown_exceptions_for_too_wide =
            block_context.possibly_thrown_exceptions_for_too_wide.clone();
        try_block_context.possibly_thrown_generic_exceptions_for_too_wide =
            block_context.possibly_thrown_generic_exceptions_for_too_wide.clone();
        try_block_context.variables_possibly_in_scope = block_context.variables_possibly_in_scope.clone();
        try_block_context.flags.inherit_unknown_variables(block_context.flags);
        let has_untracked_throw_source = context.settings.check_throws
            && has_untracked_throw_source(
                context,
                &self.block,
                &try_block_context.possibly_thrown_exceptions,
                &try_block_context.possibly_thrown_generic_exceptions,
            );

        let try_leaves_loop = artifacts
            .loop_scope
            .as_ref()
            .is_some_and(|loop_scope| !loop_scope.final_actions.contains(ControlAction::None));

        let try_clauses = (!all_catches_leave).then(|| block_context.clauses.clone());
        if all_catches_leave {
            for assigned_variable_id in newly_assigned_variable_ids.keys() {
                try_block_context.remove_variable_from_conflicting_clauses(context, *assigned_variable_id, None);
            }
        } else {
            for assigned_variable_id in newly_assigned_variable_ids.keys() {
                block_context.remove_variable_from_conflicting_clauses(context, *assigned_variable_id, None);
            }
        }

        let mut original_block_context = try_block_context.clone();
        // The try body may have thrown before it read a property or method result, so the catch does not know it.
        let forgotten = forget_log.borrow().clone();
        original_block_context.locals.retain(|variable_id, _| {
            is_plain_variable_id(variable_id.as_bytes())
                || !forgotten.contains(variable_id)
                    && (old_block_context_locals.contains_key(variable_id)
                        || newly_assigned_variable_ids.contains_key(variable_id))
        });
        let mut previously_caught_classes = WordSet::default();

        let defined_before_any_throw = get_variables_set_before_any_throw(&self.block, &old_block_context_locals);
        let mut continuing_catch_seen = false;
        for (i, catch_clause) in self.catch_clauses.iter().enumerate() {
            let mut catch_block_context = original_block_context.clone();
            catch_block_context.flags.set_has_returned(false);
            let (caught_classes, has_valid_caught_classes, caught_identifiers) =
                get_caught_classes(context, &catch_block_context, artifacts, &catch_clause.hint);

            for (variable_id, variable_type) in &mut catch_block_context.locals {
                if let Some(old_type) = old_block_context_locals.get(variable_id) {
                    *variable_type = Rc::new(ttype::combine_union_types(
                        variable_type.as_ref(),
                        old_type,
                        context.codebase,
                        CombinerOptions::default(),
                    ));
                } else {
                    let mut possibly_undefined_type = (**variable_type).clone();
                    possibly_undefined_type.set_possibly_undefined(variable_type.possibly_undefined(), Some(true));

                    *variable_type = Rc::new(possibly_undefined_type);
                }
            }

            if let Some(catch_scope) = &catch_scope {
                for (variable_id, thrown_type) in &catch_scope.borrow().locals {
                    let catch_type = match catch_block_context.locals.get(variable_id) {
                        Some(existing_type) => ttype::combine_union_types(
                            existing_type,
                            thrown_type,
                            context.codebase,
                            CombinerOptions::default(),
                        ),
                        None if !is_plain_variable_id(variable_id.as_bytes()) => continue,
                        None => {
                            let mut possibly_undefined_type = (**thrown_type).clone();
                            possibly_undefined_type.set_possibly_undefined(true, Some(true));
                            possibly_undefined_type
                        }
                    };

                    catch_block_context.locals.insert(*variable_id, Rc::new(catch_type));
                }
            }

            for caught in &caught_classes {
                if context.codebase.is_instance_of(caught.as_bytes(), b"Error") {
                    context.collector.report_with_code(
                        IssueCode::AvoidCatchingError,
                        Issue::warning("Avoid catching 'Error' class instances.")
                            .with_annotation(Annotation::primary(catch_clause.hint.span()).with_message(
                                "This throwable is an instance of the `Error` class or one of its sub-classes.",
                            ))
                            .with_annotation(
                                Annotation::secondary(catch_clause.block.span())
                                    .with_message("This catch clause intercepts a critical error."),
                            )
                            .with_note("Catching these errors hides issues that should crash your app.")
                            .with_help("Remove or adjust this catch clause so errors propagate naturally."),
                    );
                }
            }

            let possibly_thrown_exceptions = std::mem::take(&mut catch_block_context.possibly_thrown_exceptions);
            let possibly_thrown_exceptions_for_too_wide =
                std::mem::take(&mut catch_block_context.possibly_thrown_exceptions_for_too_wide);
            let codebase = context.codebase;
            let is_caught_before = |caught: &Word| {
                previously_caught_classes
                    .iter()
                    .any(|previous| codebase.is_instance_of(caught.as_bytes(), previous.as_bytes()))
            };
            let is_covered_by_previous_catch = caught_classes.iter().all(is_caught_before);
            let catches_generic_throw = catch_block_context
                .possibly_thrown_generic_exceptions
                .iter()
                .any(|generic_throw| generic_throw_is_caught(context, generic_throw, &caught_classes));
            if context.settings.check_throws
                && context.settings.check_dead_catch
                && has_valid_caught_classes
                && (is_covered_by_previous_catch
                    || (!has_untracked_throw_source
                        && !possibly_thrown_exceptions.keys().any(|thrown| {
                            caught_classes.iter().any(|caught| could_be_caught(context, *thrown, *caught))
                        })
                        && !catches_generic_throw))
            {
                context.collector.report_with_code(
                    IssueCode::DeadCatch,
                    Issue::warning(
                        "This `catch` clause cannot catch any exception thrown in its associated `try` block.",
                    )
                    .with_annotation(
                        Annotation::primary(catch_clause.hint.span())
                            .with_message("No possible thrown exception matches this caught type."),
                    )
                    .with_annotation(
                        Annotation::secondary(self.block.span())
                            .with_message("The associated `try` block has no matching thrown exception."),
                    )
                    .with_help(
                        "Remove the unreachable `catch` clause or make the `try` body throw a compatible exception.",
                    ),
                );
            } else if context.settings.check_throws && context.settings.check_dead_catch {
                for (caught, span) in caught_identifiers.iter().filter(|(caught, _)| is_caught_before(caught)) {
                    context.collector.report_with_code(
                        IssueCode::DeadCatch,
                        Issue::warning(format!("This `catch` clause never catches `{caught}`."))
                            .with_annotation(
                                Annotation::primary(*span).with_message("An earlier `catch` already catches this type"),
                            )
                            .with_help(format!("Remove `{caught}` from this `catch`, or move the clause up.")),
                    );
                }
            }

            let mut caught_exception_types = WordSet::default();
            let mut definitely_defined_locals: Option<WordSet> = None;
            for caught_class in &caught_classes {
                for possibly_thrown_exception in
                    possibly_thrown_exceptions.keys().chain(possibly_thrown_exceptions_for_too_wide.keys())
                {
                    if possibly_thrown_exception.as_bytes().eq_ignore_ascii_case(caught_class.as_bytes())
                        || context
                            .codebase
                            .is_instance_of(possibly_thrown_exception.as_bytes(), caught_class.as_bytes())
                    {
                        if caught_exception_types.insert(*possibly_thrown_exception)
                            && let Some(entry_locals) = exception_entry_locals.get(possibly_thrown_exception)
                        {
                            for entry_locals in entry_locals {
                                intersect_definitely_defined_locals(&mut definitely_defined_locals, entry_locals);
                            }
                        }

                        original_block_context.possibly_thrown_exceptions.remove(possibly_thrown_exception);
                        original_block_context
                            .possibly_thrown_exceptions_for_too_wide
                            .remove(possibly_thrown_exception);
                        block_context.possibly_thrown_exceptions.remove(possibly_thrown_exception);
                        block_context.possibly_thrown_exceptions_for_too_wide.remove(possibly_thrown_exception);
                        catch_block_context.possibly_thrown_exceptions.remove(possibly_thrown_exception);
                        catch_block_context.possibly_thrown_exceptions_for_too_wide.remove(possibly_thrown_exception);
                    }
                }
            }

            let mut fully_caught_classes = previously_caught_classes.clone();
            fully_caught_classes.extend(caught_classes.iter().copied());
            let caught_type = TUnion::new(
                fully_caught_classes
                    .iter()
                    .map(|caught_class| TAtomic::Object(TObject::new_named(*caught_class)))
                    .collect(),
            );
            let caught_generic_exceptions = catch_block_context
                .possibly_thrown_generic_exceptions
                .iter()
                .chain(catch_block_context.possibly_thrown_generic_exceptions_for_too_wide.iter())
                .filter(|generic_throw| {
                    generic_throw_is_contained_by(context, generic_throw, &caught_type, &fully_caught_classes)
                })
                .cloned()
                .collect::<Vec<_>>();

            for generic_throw in caught_generic_exceptions {
                for (_, entry_locals) in
                    generic_exception_entry_locals.iter().filter(|(thrown_generic, _)| thrown_generic == &generic_throw)
                {
                    intersect_definitely_defined_locals(&mut definitely_defined_locals, entry_locals);
                }

                original_block_context
                    .possibly_thrown_generic_exceptions
                    .retain(|thrown_generic| thrown_generic != &generic_throw);
                original_block_context
                    .possibly_thrown_generic_exceptions_for_too_wide
                    .retain(|thrown_generic| thrown_generic != &generic_throw);
                block_context
                    .possibly_thrown_generic_exceptions
                    .retain(|thrown_generic| thrown_generic != &generic_throw);
                block_context
                    .possibly_thrown_generic_exceptions_for_too_wide
                    .retain(|thrown_generic| thrown_generic != &generic_throw);
                catch_block_context
                    .possibly_thrown_generic_exceptions
                    .retain(|thrown_generic| thrown_generic != &generic_throw);
                catch_block_context
                    .possibly_thrown_generic_exceptions_for_too_wide
                    .retain(|thrown_generic| thrown_generic != &generic_throw);
            }

            for variable_id in
                definitely_defined_locals.into_iter().flatten().chain(defined_before_any_throw.iter().copied())
            {
                let Some(variable_type) = catch_block_context.locals.get_mut(&variable_id) else {
                    continue;
                };

                if !variable_type.possibly_undefined() && !variable_type.possibly_undefined_from_try() {
                    continue;
                }

                let mut defined_variable_type = (**variable_type).clone();
                defined_variable_type.set_possibly_undefined(false, Some(false));
                *variable_type = Rc::new(defined_variable_type);
            }

            catch_block_context.clauses = vec![];
            if let Some(catch_variable) = catch_clause.variable.as_ref() {
                let exception_type = TUnion::new(
                    caught_classes
                        .iter()
                        .map(|caught_class| {
                            let mut exception = TAtomic::Object(TObject::Named(TNamedObject::new(*caught_class)));
                            if !context.codebase.is_instance_of(caught_class.as_bytes(), b"Throwable") {
                                exception.add_intersection_type(TAtomic::Object(TObject::Named(TNamedObject::new(
                                    word("Throwable"),
                                ))));
                            }

                            exception
                        })
                        .collect(),
                );

                let catch_var_name = Word::from(catch_variable.name);
                catch_block_context.locals.insert(catch_var_name, Rc::new(exception_type));
                catch_block_context.remove_variable_from_conflicting_clauses(context, catch_var_name, None);
                catch_block_context.variables_possibly_in_scope.insert(catch_var_name);
                catch_block_context.possibly_assigned_variable_ids.insert(catch_var_name);
            }

            let old_catch_assigned_variable_ids = std::mem::take(&mut catch_block_context.assigned_variable_ids);

            analyze_statements(catch_clause.block.statements.as_slice(), context, &mut catch_block_context, artifacts)?;

            // recalculate in case there's a no-return clause
            if let Some(actions) = catch_actions.get_mut(i) {
                *actions = ControlAction::from_statements(
                    catch_clause.block.statements.iter().collect::<Vec<_>>(),
                    vec![],
                    Some(artifacts),
                    true,
                );
            }

            all_catches_leave = catch_actions.iter().all(|actions| !actions.contains(ControlAction::None));

            let new_catch_assigned_variables_ids = catch_block_context.assigned_variable_ids.clone();
            catch_block_context.assigned_variable_ids.extend(old_catch_assigned_variable_ids);

            inherit_branch_context_properties(context, block_context, &catch_block_context);

            let catch_doesnt_leave_parent_scope = catch_actions[i].contains(ControlAction::None);

            if catch_doesnt_leave_parent_scope {
                definitely_defined.retain(|variable_id| catch_block_context.is_definitely_defined(*variable_id));

                let end_action_only =
                    try_block_control_actions.len() == 1 && try_block_control_actions.contains(ControlAction::End);

                let first_continuing_catch = !continuing_catch_seen;
                continuing_catch_seen = true;

                if end_action_only && !first_continuing_catch {
                    let missing_here = block_context
                        .locals
                        .keys()
                        .filter(|variable_id| {
                            !catch_block_context.locals.contains_key(*variable_id)
                                && !old_block_context_locals.contains_key(*variable_id)
                        })
                        .copied()
                        .collect::<Vec<_>>();

                    for variable_id in missing_here {
                        if let Some(variable_type) = block_context.locals.get_mut(&variable_id) {
                            Rc::make_mut(variable_type).set_possibly_undefined(true, None);
                        }

                        block_context.possibly_undefined_variable_ids.insert(variable_id);
                    }
                }

                for (variable_id, variable_type) in &catch_block_context.locals {
                    if end_action_only && first_continuing_catch {
                        block_context.locals.insert(*variable_id, Rc::clone(variable_type));
                    } else if let Some(existing_type) = block_context.locals.get(variable_id) {
                        block_context.locals.insert(
                            *variable_id,
                            Rc::new(ttype::combine_union_types(
                                existing_type.as_ref(),
                                variable_type.as_ref(),
                                context.codebase,
                                CombinerOptions::default(),
                            )),
                        );
                    } else if is_plain_variable_id(variable_id.as_bytes()) {
                        let mut possibly_undefined_type = (**variable_type).clone();
                        possibly_undefined_type.set_possibly_undefined(true, None);
                        block_context.locals.insert(*variable_id, Rc::new(possibly_undefined_type));
                        block_context.possibly_undefined_variable_ids.insert(*variable_id);
                    }
                }

                // A property or offset the catch no longer knows, for example after reassigning its object, is unknown after it.
                block_context.locals.retain(|variable_id, _| {
                    is_plain_variable_id(variable_id.as_bytes()) || catch_block_context.locals.contains_key(variable_id)
                });

                for variable_id in new_catch_assigned_variables_ids.keys() {
                    block_context.remove_variable_from_conflicting_clauses(context, *variable_id, None);
                }

                block_context.merge_references(&catch_block_context);
                block_context.variables_possibly_in_scope.extend(catch_block_context.variables_possibly_in_scope);
                block_context
                    .possibly_assigned_variable_ids
                    .extend(catch_block_context.possibly_assigned_variable_ids.iter().copied());
            } else if self.finally_clause.is_some() {
                block_context.variables_possibly_in_scope.extend(catch_block_context.variables_possibly_in_scope);
            }

            if let Some(mut finally_scope) = try_block_context.finally_scope.as_ref().map(|s| s.borrow_mut()) {
                for (variable_id, variable_type) in &catch_block_context.locals {
                    let resulting_type = if let Some(finally_variable_type) = finally_scope.locals.get(variable_id) {
                        let mut combined = ttype::combine_union_types(
                            finally_variable_type.as_ref(),
                            variable_type.as_ref(),
                            context.codebase,
                            CombinerOptions::default(),
                        );
                        if !old_block_context_locals.contains_key(variable_id) {
                            combined.set_possibly_undefined(true, Some(true));
                        }
                        combined
                    } else {
                        let mut finally_variable_type = (**variable_type).clone();
                        if !old_block_context_locals.contains_key(variable_id) {
                            finally_variable_type.set_possibly_undefined(true, Some(true));
                        }

                        finally_variable_type
                    };

                    finally_scope.locals.insert(*variable_id, Rc::new(resulting_type));
                }
            }

            if has_valid_caught_classes {
                previously_caught_classes.extend(caught_classes.iter().copied());
            }
        }

        if all_catches_leave && let Some(try_clauses) = try_clauses {
            block_context.clauses = try_clauses;
        }

        if !try_leaves_loop && let Some(loop_scope) = artifacts.loop_scope.as_mut() {
            loop_scope.final_actions.insert(ControlAction::None);
        }

        block_context.forget_logs.pop();

        let mut finally_has_returned = false;
        if let Some(finally_clause) = self.finally_clause.as_ref() {
            let finally_actions = ControlAction::from_statements(
                finally_clause.block.statements.iter().collect(),
                vec![],
                Some(artifacts),
                true,
            );

            if !finally_actions.contains(ControlAction::None)
                && let (Some(loop_scope), Some(loop_final_actions)) =
                    (artifacts.loop_scope.as_mut(), loop_final_actions.as_deref())
            {
                restore_loop_final_actions(loop_scope, loop_final_actions);
            }

            // SAFETY: when a try statement has a `finally_clause`, the finally scope is always
            // initialized on `try_block_context` before reaching this point, so the `Option` is
            // guaranteed to be `Some`.
            let finally_scope = unsafe {
                try_block_context
                    .finally_scope
                    .take()
                    .map(|scope| scope.as_ref().clone())
                    .map(std::cell::RefCell::into_inner)
                    .unwrap_unchecked()
            };

            let mut finally_block_context = block_context.clone();
            finally_block_context.assigned_variable_ids = WordMap::default();
            finally_block_context.possibly_assigned_variable_ids = WordSet::default();
            let finally_entry_locals = finally_scope.locals.clone();
            finally_block_context.locals = finally_scope.locals;
            finally_block_context.locals.retain(|variable_id, _| {
                is_plain_variable_id(variable_id.as_bytes()) || !forget_log.borrow().contains(variable_id)
            });
            let finally_forget_log = Rc::new(RefCell::new(WordSet::default()));
            finally_block_context.forget_logs.push(Rc::clone(&finally_forget_log));
            finally_block_context.clauses = entry_clauses
                .unwrap_or_default()
                .into_iter()
                .filter(|clause| {
                    clause.possibilities.keys().all(|variable_id| {
                        match (finally_block_context.locals.get(variable_id), old_block_context_locals.get(variable_id))
                        {
                            (Some(finally_type), Some(entry_type)) => finally_type == entry_type,
                            _ => false,
                        }
                    })
                })
                .collect();
            for var_id in finally_block_context.locals.keys() {
                if !old_block_context_locals.contains_key(var_id) {
                    finally_block_context.possibly_undefined_variable_ids.insert(*var_id);
                }
            }
            finally_block_context.flags.set_has_returned(false);
            let finally_entry_clauses = finally_block_context.clauses.clone();

            analyze_statements(
                finally_clause.block.statements.as_slice(),
                context,
                &mut finally_block_context,
                artifacts,
            )?;

            if ControlAction::from_statements(
                finally_clause.block.statements.iter().collect(),
                vec![],
                Some(artifacts),
                true,
            )
            .contains(ControlAction::None)
            {
                inherit_branch_effects(context, block_context, &finally_block_context);
            } else {
                let finally_span = finally_clause.span();
                let thrown_in_finally = |exceptions: &WordMap<HashSet<Span>>| -> WordMap<HashSet<Span>> {
                    exceptions
                        .iter()
                        .filter_map(|(exception, spans)| {
                            let spans: HashSet<Span> =
                                spans.iter().filter(|span| finally_span.contains(&span.start)).copied().collect();

                            (!spans.is_empty()).then_some((*exception, spans))
                        })
                        .collect()
                };

                block_context.possibly_thrown_exceptions =
                    thrown_in_finally(&finally_block_context.possibly_thrown_exceptions);
                block_context.possibly_thrown_exceptions_for_too_wide =
                    thrown_in_finally(&finally_block_context.possibly_thrown_exceptions_for_too_wide);
                block_context.possibly_thrown_generic_exceptions = finally_block_context
                    .possibly_thrown_generic_exceptions
                    .iter()
                    .filter(|exception| finally_span.contains(&exception.span.start))
                    .cloned()
                    .collect();
                block_context.possibly_thrown_generic_exceptions_for_too_wide = finally_block_context
                    .possibly_thrown_generic_exceptions_for_too_wide
                    .iter()
                    .filter(|exception| finally_span.contains(&exception.span.start))
                    .cloned()
                    .collect();
            }

            finally_has_returned = finally_block_context.flags.has_returned();

            let finally_initialized_properties: Vec<Word> = finally_block_context
                .definitely_initialized_properties
                .difference(&block_context.definitely_initialized_properties)
                .copied()
                .collect();
            let finally_called_methods: Vec<Word> = finally_block_context
                .definitely_called_methods
                .difference(&block_context.definitely_called_methods)
                .copied()
                .collect();

            for (return_span, mut initialized_properties, mut called_methods) in finally_scope.constructor_returns {
                initialized_properties.extend(finally_initialized_properties.iter().copied());
                called_methods.extend(finally_called_methods.iter().copied());

                match &block_context.finally_scope {
                    Some(outer_finally_scope) => outer_finally_scope.borrow_mut().constructor_returns.push((
                        return_span,
                        initialized_properties,
                        called_methods,
                    )),
                    None => {
                        if let Some(FunctionLikeIdentifier::Method(class_name, _)) =
                            block_context.scope.get_function_like_identifier()
                        {
                            artifacts
                                .constructor_returns
                                .insert((class_name, return_span), (initialized_properties, called_methods));
                        }
                    }
                }
            }

            block_context.definitely_initialized_properties.extend(finally_initialized_properties);
            block_context.definitely_called_methods.extend(finally_called_methods);
            block_context
                .possibly_initialized_properties
                .extend(finally_block_context.possibly_initialized_properties.iter().copied());

            let finally_assigned_variable_ids: Vec<Word> = finally_block_context
                .possibly_assigned_variable_ids
                .iter()
                .filter(|variable_id| !variable_id.as_bytes().iter().any(|byte| matches!(byte, b'[' | b'-' | b':')))
                .copied()
                .collect();

            let forgets_known_members =
                forget_log.borrow().iter().any(|variable_id| block_context.locals.contains_key(variable_id));
            let skips_completion =
                finally_has_returned || (finally_assigned_variable_ids.is_empty() && !forgets_known_members);
            let completion_locals = if skips_completion {
                None
            } else {
                let mut completion_context = block_context.clone();
                completion_context.forget_logs.push(Rc::clone(&finally_forget_log));
                if self.catch_clauses.is_empty() {
                    for (variable_id, variable_type) in &mut completion_context.locals {
                        if variable_type.possibly_undefined_from_try() && definitely_defined.contains(variable_id) {
                            Rc::make_mut(variable_type).set_possibly_undefined(false, Some(false));
                        }
                    }
                }

                Some(get_locals_after_finally(finally_clause, context, completion_context, artifacts)?)
            };

            let forgotten_in_finally = finally_forget_log.take();
            for jump in finally_scope.jumps {
                let mut jump_locals = jump.locals;
                if !finally_assigned_variable_ids.is_empty() {
                    let mut jump_context = block_context.clone();
                    jump_context.locals = jump_locals;
                    jump_context.clauses.clone_from(&finally_entry_clauses);
                    jump_locals = get_locals_after_finally(finally_clause, context, jump_context, artifacts)?;
                }

                jump_locals.retain(|variable_id, _| !forgotten_in_finally.contains(variable_id));
                let block_locals = std::mem::replace(&mut block_context.locals, jump_locals);
                record_jump(context, block_context, artifacts, jump.target_index, jump.is_continue);
                block_context.locals = block_locals;
            }

            block_context.possibly_undefined_variable_ids.extend(finally_block_context.possibly_undefined_variable_ids);

            block_context.forget_members(context, forgotten_in_finally);
            for variable_id in &finally_assigned_variable_ids {
                block_context.remove_access_paths_of(*variable_id);
            }

            for variable_id in &finally_block_context.possibly_assigned_variable_ids {
                if !finally_block_context.locals.contains_key(variable_id)
                    && !variable_id.as_bytes().contains(&b'[')
                    && !variable_id.as_bytes().contains(&b'-')
                    && !variable_id.as_bytes().contains(&b':')
                {
                    block_context.remove_variable(variable_id.as_bytes(), true, context);
                }
            }

            for (variable_id, finally_type) in &finally_block_context.locals {
                if finally_block_context.assigned_variable_ids.contains_key(variable_id)
                    || finally_entry_locals.get(variable_id) == Some(finally_type)
                {
                    continue;
                }

                let Some(current_type) = block_context.locals.get(variable_id) else {
                    continue;
                };

                if current_type != finally_type
                    && union_comparator::is_contained(context.codebase, finally_type, current_type)
                {
                    let mut narrowed_type = (**finally_type).clone();
                    narrowed_type.set_possibly_undefined(
                        current_type.possibly_undefined(),
                        Some(current_type.possibly_undefined_from_try()),
                    );
                    block_context.locals.insert(*variable_id, Rc::new(narrowed_type));
                }
            }

            for (variable_id, _) in finally_block_context.assigned_variable_ids {
                let finally_variable_type = finally_block_context.locals.remove(&variable_id);
                if let Some(finally_variable_type) = finally_variable_type {
                    block_context.locals.insert(variable_id, finally_variable_type);
                }
            }

            if let Some(mut completion_locals) = completion_locals {
                for variable_id in finally_assigned_variable_ids {
                    match completion_locals.remove(&variable_id) {
                        Some(variable_type) => {
                            block_context.locals.insert(variable_id, variable_type);
                        }
                        None => block_context.remove_variable(variable_id.as_bytes(), true, context),
                    }
                }
            }
        }

        if let Some(pre_try_clauses) = pre_try_clauses
            && !all_catches_leave
        {
            block_context.clauses.retain(|clause| pre_try_clauses.contains(clause));
        }

        for variable_id in definitely_defined {
            let Some(variable_type) = block_context.locals.get_mut(&variable_id) else {
                continue;
            };

            if !variable_type.possibly_undefined_from_try() {
                continue;
            }

            let mut defined_variable_type = (**variable_type).clone();
            defined_variable_type.set_possibly_undefined(false, Some(false));

            *variable_type = Rc::new(defined_variable_type);
        }

        for (possibly_thrown_exception, throw_spans) in existing_thrown_exceptions {
            block_context.possibly_thrown_exceptions.entry(possibly_thrown_exception).or_default().extend(throw_spans);
        }

        for thrown_generic in existing_thrown_generic_exceptions {
            block_context.possibly_thrown_generic_exceptions.insert(thrown_generic);
        }

        for (possibly_thrown_exception, throw_spans) in existing_too_wide_thrown_exceptions {
            block_context
                .possibly_thrown_exceptions_for_too_wide
                .entry(possibly_thrown_exception)
                .or_default()
                .extend(throw_spans);
        }

        for thrown_generic in existing_too_wide_thrown_generic_exceptions {
            block_context.possibly_thrown_generic_exceptions_for_too_wide.insert(thrown_generic);
        }

        block_context.flags.set_has_returned(
            finally_has_returned
                || (!try_block_control_actions.contains(ControlAction::None)
                    && (self.catch_clauses.is_empty() || all_catches_leave)),
        );

        Ok(())
    }
}

fn snapshot_loop_final_actions(loop_scope: &LoopScope) -> Vec<ControlActionSet> {
    let mut final_actions = Vec::new();
    let mut current_loop_scope = Some(loop_scope);

    while let Some(loop_scope) = current_loop_scope {
        final_actions.push(loop_scope.final_actions.clone());
        current_loop_scope = loop_scope.parent_loop.as_deref();
    }

    final_actions
}

fn restore_loop_final_actions(loop_scope: &mut LoopScope, final_actions: &[ControlActionSet]) {
    let Some((final_actions, parent_final_actions)) = final_actions.split_first() else {
        return;
    };

    loop_scope.final_actions.clone_from(final_actions);

    if let Some(parent_loop) = loop_scope.parent_loop.as_deref_mut() {
        restore_loop_final_actions(parent_loop, parent_final_actions);
    }
}

/// Intersects definitely defined locals from paths that can enter the same catch clause.
fn intersect_definitely_defined_locals(definitely_defined_locals: &mut Option<WordSet>, entry_locals: &WordSet) {
    match definitely_defined_locals {
        Some(definitely_defined_locals) => {
            definitely_defined_locals.retain(|variable_id| entry_locals.contains(variable_id));
        }
        None => {
            *definitely_defined_locals = Some(entry_locals.clone());
        }
    }
}

fn get_locals_after_finally<'ctx, 'arena, A>(
    finally_clause: &TryFinallyClause<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    mut block_context: BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<WordMap<Rc<TUnion>>, AnalysisError>
where
    A: Arena,
{
    block_context.assigned_variable_ids = WordMap::default();
    block_context.possibly_assigned_variable_ids = WordSet::default();
    block_context.flags.set_has_returned(false);

    artifacts.begin_expression_type_checkpoint();
    let (result, _) = context.record(|context| {
        analyze_statements(finally_clause.block.statements.as_slice(), context, &mut block_context, artifacts)
    });
    artifacts.finish_expression_type_checkpoint(if result.is_ok() {
        CheckpointAction::Rollback
    } else {
        CheckpointAction::Keep
    });
    result?;

    Ok(block_context.locals)
}

fn get_caught_classes<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    block_context: &BlockContext<'_>,
    artifacts: &mut AnalysisArtifacts,
    hint: &Hint<'arena>,
) -> (WordSet, bool, WordMap<Span>)
where
    A: Arena,
{
    let mut caught_identifiers: WordMap<Span> = WordMap::default();

    fn walk<'arena, A>(context: &mut Context<'_, 'arena, A>, hint: &Hint<'arena>, caught: &mut WordMap<Span>)
    where
        A: Arena,
    {
        match hint {
            Hint::Identifier(identifier) => {
                let name_bytes = context.resolved_names.get(identifier);
                let name = mago_bytes::BytesDisplay(name_bytes);
                let id = word(name_bytes);

                if let Some(&first_span) = caught.get(&id) {
                    context.collector.report_with_code(
                        IssueCode::DuplicateCaughtType,
                        Issue::error(format!(
                            "Type `{name}` is caught multiple times in the same `catch` clause.",
                        ))
                        .with_annotation(
                            Annotation::primary(hint.span())
                                .with_message("This type is a duplicate occurrence here"),
                        )
                        .with_annotation(
                            Annotation::secondary(first_span)
                                .with_message(format!("`{name}` was already specified here")),
                        )
                        .with_help("Remove the redundant type from the `catch` union. Each exception type should only be listed once."),
                    );
                } else {
                    caught.insert(id, hint.span());
                }
            }
            Hint::Union(union_hint) => {
                walk(context, union_hint.left, caught);
                walk(context, union_hint.right, caught);
            }
            _ => {
                context.collector.report_with_code(
                    IssueCode::InvalidCatchType,
                    Issue::error("Invalid type used in `catch` declaration. Only class or interface names are allowed.")
                    .with_annotation(
                        Annotation::primary(hint.span())
                            .with_message("This type is not a valid class or interface name for a `catch` block."),
                    )
                    .with_note(
                        "PHP `catch` blocks require a class or interface name to specify the type of exceptions to be caught. Primitive types (e.g., `int`, `string`), arrays, or other non-class types are not permitted here."
                    )
                    .with_help(
                        "Use a valid class or interface name (e.g., `Exception`, `MyCustomError`), or a union of them (e.g., `FooException | BarException`)."
                    ),
                );
            }
        }
    }

    walk(context, hint, &mut caught_identifiers);

    let throwable = word(b"Throwable");
    let mut caught_classes: WordSet =
        WordSet::with_capacity_and_hasher(caught_identifiers.len(), foldhash::fast::FixedState::default());
    for (&caught_type, &caught_span) in &caught_identifiers {
        artifacts.symbol_references.add_reference_to_symbol(
            &block_context.scope,
            caught_type.to_ascii_lowercase(),
            false,
        );

        if caught_type.as_bytes().eq_ignore_ascii_case(b"throwable")
            || caught_type.as_bytes().eq_ignore_ascii_case(b"exception")
            || caught_type.as_bytes().eq_ignore_ascii_case(b"error")
        {
            caught_classes.insert(caught_type);
            continue;
        }

        let Some(class_like_metadata) = context.codebase.get_class_like(caught_type.as_bytes()) else {
            context.collector.report_with_code(
                IssueCode::NonExistentCatchType,
                Issue::error(format!("Attempting to catch an undefined class or interface: `{caught_type}`."))
                .with_annotation(
                    Annotation::primary(caught_span)
                        .with_message(format!("Type `{caught_type}` is not defined or cannot be found")),
                )
                .with_note(
                    "Types used in `catch` blocks must be existing and autoloadable classes or interfaces."
                )
                .with_help(
                    "Check for typos in the type name. Ensure the class/interface is correctly defined, namespaced, and that your autoloader can find it."
                ),
            );

            continue;
        };

        if class_like_metadata.kind.is_enum() || class_like_metadata.kind.is_trait() {
            let kind_str = if class_like_metadata.kind.is_enum() { "an enum" } else { "a trait" };

            context.collector.report_with_code(
                IssueCode::InvalidCatchTypeNotClassOrInterface,
                Issue::error(format!(
                    "Only classes or interfaces can be caught, but `{caught_type}` is {kind_str}.",
                ))
                .with_annotation(
                    Annotation::primary(caught_span)
                        .with_message(format!("Cannot catch `{caught_type}` because it is {kind_str}")),
                )
                .with_annotation(
                    Annotation::secondary(class_like_metadata.name_span.unwrap_or(class_like_metadata.span))
                        .with_message(format!("`{caught_type}` is defined as {kind_str} here")),
                )
                .with_note("PHP `catch` blocks require a class or interface type. Enums and traits are not valid types for catching exceptions as they cannot be thrown or extend `Throwable`.")
                .with_help("Specify a class or interface that implements `Throwable` (e.g., `Exception`, `Error`, or a custom exception class)."),
            );

            continue;
        }

        let is_interface = class_like_metadata.kind.is_interface();
        let is_throwable =
            is_interface || context.codebase.is_instance_of(caught_type.as_bytes(), throwable.as_bytes());
        if !is_throwable {
            context.collector.report_with_code(
                IssueCode::CatchTypeNotThrowable,
                Issue::error(format!(
                    "The type `{caught_type}` caught in a catch block must implement the `Throwable` interface.",
                ))
                .with_annotation(
                    Annotation::primary(caught_span)
                        .with_message(format!("`{caught_type}` is not an instance of `Throwable`")),
                )
                .with_annotation(
                    Annotation::secondary(class_like_metadata.name_span.unwrap_or(class_like_metadata.span))
                        .with_message(format!("`{caught_type}` defined here does not implement `Throwable`")),
                )
                .with_note("In PHP, only objects that implement the `Throwable` interface (this includes `Exception` and `Error` classes and their children) can be caught in a `catch` block.")
                .with_help(format!("Ensure that `{caught_type}` implements the `Throwable` interface, or catch a more general exception type like `Exception` or `Throwable` itself.")),
            );

            continue;
        }

        caught_classes.insert(caught_type);
    }

    let has_valid_caught_classes = !caught_classes.is_empty();
    if !has_valid_caught_classes {
        context.collector.report_with_code(
            IssueCode::NoValidCatchTypeFound,
            Issue::error(
                "None of the types specified in the `catch` declaration are valid catchable exceptions."
            )
            .with_annotation(
                Annotation::primary(hint.span())
                    .with_message("This type declaration does not resolve to any class/interface that can be caught."),
            )
            .with_help(
                "Ensure the type hint contains at least one valid class or interface name that implements `Throwable` (e.g., `\\Exception`, `\\MyCustomError`). If all types in the hint are invalid for catching, this `catch` block will not catch exceptions based on this type hint."
            )
            .with_note(
                "To be caught, a type must be a defined class or interface that implements the `Throwable` interface. This can occur if specified types are undefined, are enums/traits, are primitive types, or are classes/interfaces that do not implement `Throwable`."
            )
            .with_note(
                "For analysis purposes, if no valid types were found, Mago might internally default to treating this as `catch (\\Throwable $e)` for subsequent control flow analysis."
            ),
        );

        caught_classes.insert(throwable);
    }

    (caught_classes, has_valid_caught_classes, caught_identifiers)
}

/// Returns whether an exception represented by `thrown` could match `caught`.
///
/// The throw set stores declared types, which may include subclasses. Incomplete metadata and
/// interface intersections therefore need conservative handling to avoid false unreachable-catch
/// reports.
fn could_be_caught<A>(context: &Context<'_, '_, A>, thrown: Word, caught: Word) -> bool
where
    A: Arena,
{
    let thrown_name = thrown.as_bytes();
    let caught_name = caught.as_bytes();

    if thrown_name.eq_ignore_ascii_case(caught_name)
        || context.codebase.is_instance_of(thrown_name, caught_name)
        || context.codebase.is_instance_of(caught_name, thrown_name)
    {
        return true;
    }

    let Some(thrown_metadata) = context.codebase.get_class_like(thrown_name) else {
        return true;
    };
    let Some(caught_metadata) = context.codebase.get_class_like(caught_name) else {
        return true;
    };

    let thrown_is_interface = thrown_metadata.kind.is_interface();
    let caught_is_interface = caught_metadata.kind.is_interface();
    if thrown_is_interface && caught_is_interface {
        return true;
    }

    if thrown_is_interface && caught_metadata.kind.is_class() {
        return !caught_metadata.flags.is_final();
    }

    if caught_is_interface && thrown_metadata.kind.is_class() {
        return !thrown_metadata.flags.is_final();
    }

    false
}

fn generic_throw_is_caught<A>(
    context: &Context<'_, '_, A>,
    generic_throw: &PossiblyThrownGenericException,
    caught_classes: &WordSet,
) -> bool
where
    A: Arena,
{
    let caught_type = TUnion::new(
        caught_classes.iter().map(|caught_class| TAtomic::Object(TObject::new_named(*caught_class))).collect(),
    );

    generic_throw_is_contained_by(context, generic_throw, &caught_type, caught_classes)
        || generic_throw.object_names.iter().any(|thrown_name| {
            caught_classes.iter().any(|caught_class| could_be_caught(context, *thrown_name, *caught_class))
        })
}

fn generic_throw_is_contained_by<A>(
    context: &Context<'_, '_, A>,
    generic_throw: &PossiblyThrownGenericException,
    caught_type: &TUnion,
    caught_classes: &WordSet,
) -> bool
where
    A: Arena,
{
    let thrown_type = TUnion::from_atomic(generic_throw.atomic_type.clone());
    if union_comparator::is_contained(context.codebase, &thrown_type, caught_type) {
        return true;
    }

    !generic_throw.object_names.is_empty()
        && generic_throw.object_names.iter().all(|thrown_name| {
            if thrown_name.as_bytes().eq_ignore_ascii_case(b"Throwable") {
                return caught_classes_cover_throwable(context, caught_classes);
            }

            caught_classes
                .iter()
                .any(|caught_class| context.codebase.is_instance_of(thrown_name.as_bytes(), caught_class.as_bytes()))
        })
}

fn caught_classes_cover_throwable<A>(context: &Context<'_, '_, A>, caught_classes: &WordSet) -> bool
where
    A: Arena,
{
    let catches_supertype = |supertype: &[u8]| {
        caught_classes.iter().any(|caught_class| {
            supertype.eq_ignore_ascii_case(caught_class.as_bytes())
                || context.codebase.is_instance_of(supertype, caught_class.as_bytes())
        })
    };

    catches_supertype(b"Throwable") || (catches_supertype(b"Exception") && catches_supertype(b"Error"))
}

fn get_variables_set_before_any_throw(block: &Block<'_>, outer_locals: &WordMap<Rc<TUnion>>) -> WordSet {
    let variables: WordSet = block
        .statements
        .iter()
        .map_while(|statement| match statement {
            Statement::Expression(ExpressionStatement {
                expression:
                    Expression::Assignment(Assignment {
                        lhs: Expression::Variable(Variable::Direct(variable)),
                        operator: AssignmentOperator::Assign(_),
                        rhs,
                    }),
                ..
            }) if cannot_throw(rhs) => Some(word(variable.name)),
            _ => None,
        })
        .take_while(|variable| !outer_locals.contains_key(variable))
        .collect();

    let may_unset_them = !variables.is_empty()
        && !Node::Block(block).filter_map(|node| matches!(node, Node::Unset(_)).then_some(())).is_empty();

    if may_unset_them { WordSet::default() } else { variables }
}

fn cannot_throw(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Parenthesized(parenthesized) => cannot_throw(parenthesized.expression),
        Expression::Literal(_)
        | Expression::MagicConstant(_)
        | Expression::Closure(_)
        | Expression::ArrowFunction(_)
        | Expression::Variable(Variable::Direct(_)) => true,
        Expression::Array(array) => array.elements.iter().all(element_cannot_throw),
        Expression::LegacyArray(array) => array.elements.iter().all(element_cannot_throw),
        _ => false,
    }
}

fn element_cannot_throw(element: &ArrayElement<'_>) -> bool {
    match element {
        ArrayElement::KeyValue(element) => matches!(element.key, Expression::Literal(_)) && cannot_throw(element.value),
        ArrayElement::Value(element) => cannot_throw(element.value),
        _ => false,
    }
}

fn has_untracked_throw_source<'arena, A>(
    context: &Context<'_, 'arena, A>,
    block: &Block<'arena>,
    possibly_thrown_exceptions: &WordMap<HashSet<Span>>,
    possibly_thrown_generic_exceptions: &HashSet<PossiblyThrownGenericException>,
) -> bool
where
    A: Arena,
{
    Node::Block(block)
        .filter_map(|node| match node {
            Node::Call(call) => {
                let span = call.span();
                if has_tracked_throw_span(possibly_thrown_exceptions, possibly_thrown_generic_exceptions, span) {
                    return None;
                }

                match call {
                    mago_syntax::cst::Call::Function(function_call) => {
                        let Expression::Identifier(identifier) = function_call.function else {
                            return Some(());
                        };

                        if identifier.last_segment().eq_ignore_ascii_case(b"json_decode") {
                            return Some(());
                        }

                        let Some(function) = context.codebase.get_function(identifier.value()) else {
                            return Some(());
                        };

                        let has_untracked_thrown_types = if function.flags.is_internal() {
                            !function.thrown_types.is_empty()
                        } else {
                            function.thrown_types.is_empty()
                        };

                        has_untracked_thrown_types.then_some(())
                    }
                    _ => Some(()),
                }
            }
            Node::Instantiation(instantiation) => {
                let span = instantiation.span();
                if has_tracked_throw_span(possibly_thrown_exceptions, possibly_thrown_generic_exceptions, span) {
                    return None;
                }

                let Expression::Identifier(identifier) = instantiation.class else {
                    return Some(());
                };

                let class_name = identifier.value().trim_prefix(b"\\");
                if !context.codebase.is_instance_of(class_name, b"Throwable") {
                    return Some(());
                }

                has_untracked_throwable_constructor(context.codebase, class_name).then_some(())
            }
            Node::Foreach(_)
            | Node::Clone(_)
            | Node::ArrayAccess(_)
            | Node::PropertyAccess(_)
            | Node::NullSafePropertyAccess(_) => Some(()),
            _ => None,
        })
        .into_iter()
        .any(|_| true)
}

fn has_tracked_throw_span(
    possibly_thrown_exceptions: &WordMap<HashSet<Span>>,
    possibly_thrown_generic_exceptions: &HashSet<PossiblyThrownGenericException>,
    span: Span,
) -> bool {
    possibly_thrown_exceptions.values().any(|spans| spans.contains(&span))
        || possibly_thrown_generic_exceptions.iter().any(|generic_throw| generic_throw.span == span)
}

fn has_untracked_throwable_constructor(codebase: &CodebaseMetadata, class_name: &[u8]) -> bool {
    let Some(class_metadata) = codebase.get_class_like(class_name) else {
        return true;
    };

    let constructor_name = word("__construct");
    let mut pending = vec![class_metadata.name];
    let mut visited = WordSet::default();

    while let Some(class_name) = pending.pop() {
        if !visited.insert(class_name) {
            continue;
        }

        let Some(class_metadata) = codebase.get_class_like_by_name(class_name) else {
            return true;
        };

        if let Some(aliased_method_name) = class_metadata.trait_alias_map.get(&constructor_name).copied() {
            return has_untracked_trait_alias_constructor(
                codebase,
                class_metadata,
                constructor_name,
                aliased_method_name,
            );
        }

        let constructor_id = get_declared_method_identifier(class_metadata, constructor_name);

        if let Some(constructor_id) = constructor_id {
            let Some(constructor) = codebase.get_method_by_id(&constructor_id) else {
                return true;
            };

            let is_implicit = constructor.name_span.is_none()
                && codebase
                    .get_class_like_by_name(constructor_id.get_class_name())
                    .is_some_and(|declaring_class| constructor.span == declaring_class.span);
            if !is_implicit {
                return !constructor.flags.is_built_in();
            }
        }

        if let Some(parent_class) = class_metadata.direct_parent_class {
            pending.push(parent_class);
        }

        pending.extend(class_metadata.used_traits.iter().copied());
    }

    false
}

fn has_untracked_trait_alias_constructor(
    codebase: &CodebaseMetadata,
    class_metadata: &ClassLikeMetadata,
    constructor_name: Word,
    aliased_method_name: Word,
) -> bool {
    if let Some(declaring_method_id) = class_metadata.declaring_method_ids.get(&constructor_name).copied()
        && codebase
            .get_class_like_by_name(declaring_method_id.get_class_name())
            .is_some_and(|declaring_class| declaring_class.kind.is_trait())
    {
        return codebase.get_method_by_id(&declaring_method_id).is_none_or(|method| !method.flags.is_built_in());
    }

    let mut found_method = false;

    for trait_name in class_metadata.direct_trait_names() {
        let Some(trait_metadata) = codebase.get_class_like_by_name(trait_name) else {
            return true;
        };

        let method_id = get_declared_method_identifier(trait_metadata, aliased_method_name);

        let Some(method_id) = method_id else {
            continue;
        };

        found_method = true;
        if codebase.get_method_by_id(&method_id).is_none_or(|method| !method.flags.is_built_in()) {
            return true;
        }
    }

    !found_method
}

fn get_declared_method_identifier(class_metadata: &ClassLikeMetadata, method_name: Word) -> Option<MethodIdentifier> {
    class_metadata.declaring_method_ids.get(&method_name).copied().or_else(|| {
        class_metadata.methods.contains(&method_name).then(|| MethodIdentifier::new(class_metadata.name, method_name))
    })
}
