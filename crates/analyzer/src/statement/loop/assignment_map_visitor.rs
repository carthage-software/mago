use std::collections::BTreeMap;
use std::collections::BTreeSet;

use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::ArrowFunction;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::Closure;
use mago_syntax::cst::Construct;
use mago_syntax::cst::DoWhile;
use mago_syntax::cst::Expression;
use mago_syntax::cst::For;
use mago_syntax::cst::Foreach;
use mago_syntax::cst::ForeachTarget;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::Global;
use mago_syntax::cst::MethodCall;
use mago_syntax::cst::MethodPartialApplication;
use mago_syntax::cst::NullSafeMethodCall;
use mago_syntax::cst::Pipe;
use mago_syntax::cst::Statement;
use mago_syntax::cst::StaticItem;
use mago_syntax::cst::StaticMethodCall;
use mago_syntax::cst::TryCatchClause;
use mago_syntax::cst::UnaryPostfix;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::Unset;
use mago_syntax::cst::Variable;
use mago_syntax::cst::While;
use mago_syntax::walker::MutWalker;
use mago_word::Word;
use mago_word::word;

use crate::utils::expression::get_root_expression_id;

pub fn get_assignment_map<'ast, 'arena>(
    pre_conditions: &[&'ast Expression<'arena>],
    post_expressions: &[&'ast Expression<'arena>],
    statements: &'ast [Statement<'arena>],
) -> (BTreeMap<Word, BTreeSet<Word>>, Option<Word>, bool) {
    let mut walker = AssignmentMapWalker::default();

    for pre_condition in pre_conditions {
        walker.walk_expression(pre_condition, &mut ());
    }

    for statement in statements {
        walker.walk_statement(statement, &mut ());
    }

    for post_expression in post_expressions {
        walker.walk_expression(post_expression, &mut ());
    }

    let first_variable_id = walker.assignment_map.first_key_value().map(|(key, _)| *key);

    (walker.assignment_map, first_variable_id, walker.contains_loop)
}

/// The variables an expression assigns, writes through `++`/`--` or unsets, leaving out call arguments.
pub fn get_assigned_variable_ids(expression: &Expression<'_>) -> BTreeMap<Word, BTreeSet<Word>> {
    let mut walker = AssignmentMapWalker { skip_call_arguments: true, ..Default::default() };
    walker.walk_expression(expression, &mut ());

    walker.assignment_map
}

#[derive(Debug, Clone, Default)]
struct AssignmentMapWalker {
    assignment_map: BTreeMap<Word, BTreeSet<Word>>,
    contains_loop: bool,
    skip_call_arguments: bool,
}

impl AssignmentMapWalker {
    /// Records a write the map cannot name, such as a static call or an `include`.
    fn record_unfollowed_write(&mut self) {
        if !self.skip_call_arguments {
            let id = Word::from("*unfollowed");
            self.assignment_map.entry(id).or_default().insert(id);
        }
    }

    /// Records the variables a write target assigns, looking into nested `[...]` / `list(...)` targets.
    fn record_targets(&mut self, target: &Expression<'_>, source_id: Word) {
        if let Some(array_elements) = target.get_array_like_elements() {
            for value in array_elements.iter().filter_map(|element| element.get_value()) {
                self.record_targets(value, source_id);
            }
        } else if let Some(target_id) = get_root_expression_id(target) {
            self.assignment_map.entry(target_id).or_default().insert(source_id);
        } else {
            self.record_unfollowed_write();
        }
    }
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for AssignmentMapWalker {
    fn walk_unary_postfix(&mut self, unary_postfix: &'ast UnaryPostfix<'arena>, _context: &mut ()) {
        let root_expression_id = get_root_expression_id(unary_postfix.operand);

        if let Some(root_expression_id) = root_expression_id {
            self.assignment_map.entry(root_expression_id).or_default().insert(root_expression_id);
        }
    }

    fn walk_unary_prefix(&mut self, unary_prefix: &'ast UnaryPrefix<'arena>, context: &mut ()) {
        if unary_prefix.operator.is_increment_or_decrement() {
            let root_expression_id = get_root_expression_id(unary_prefix.operand);

            if let Some(root_expression_id) = root_expression_id {
                self.assignment_map.entry(root_expression_id).or_default().insert(root_expression_id);
            }
        } else {
            self.walk_expression(unary_prefix.operand, context);
        }
    }

    fn walk_assignment(&mut self, assignment: &'ast Assignment<'arena>, _context: &mut ()) {
        let right_expression_id = get_root_expression_id(assignment.rhs).unwrap_or_else(|| Word::from("isset"));

        self.record_targets(assignment.lhs, right_expression_id);
    }

    fn walk_in_foreach_target(&mut self, foreach_target: &'ast ForeachTarget<'arena>, _context: &mut ()) {
        match foreach_target {
            ForeachTarget::Value(target) => self.record_targets(target.value, Word::from("isset")),
            ForeachTarget::KeyValue(target) => {
                self.record_targets(target.key, Word::from("isset"));
                self.record_targets(target.value, Word::from("isset"));
            }
        }
    }

    fn walk_in_try_catch_clause(&mut self, try_catch_clause: &'ast TryCatchClause<'arena>, _context: &mut ()) {
        if let Some(variable) = &try_catch_clause.variable {
            let variable_id = word(variable.name);

            self.assignment_map.entry(variable_id).or_default().insert(variable_id);
        }
    }

    fn walk_in_global(&mut self, global: &'ast Global<'arena>, _context: &mut ()) {
        for variable in &global.variables {
            if let Variable::Direct(variable) = variable {
                let variable_id = word(variable.name);

                self.assignment_map.entry(variable_id).or_default().insert(variable_id);
            }
        }
    }

    fn walk_in_static_item(&mut self, static_item: &'ast StaticItem<'arena>, _context: &mut ()) {
        let variable_id = word(static_item.variable().name);

        self.assignment_map.entry(variable_id).or_default().insert(variable_id);
    }

    fn walk_in_argument_list(&mut self, argument_list: &'ast ArgumentList<'arena>, _context: &mut ()) {
        if self.skip_call_arguments {
            return;
        }

        for argument in &argument_list.arguments {
            let root_expression_id = get_root_expression_id(argument.value());

            if let Some(root_expression_id) = root_expression_id {
                self.assignment_map.entry(root_expression_id).or_default().insert(root_expression_id);
            }
        }
    }

    fn walk_out_method_call(&mut self, method_call: &'ast MethodCall<'arena>, _context: &mut ()) {
        let root_expression_id = get_root_expression_id(method_call.object);

        if let Some(root_expression_id) = root_expression_id {
            self.assignment_map.entry(root_expression_id).or_default().insert(Word::from("isset"));
        }
    }

    fn walk_out_null_safe_method_call(&mut self, method_call: &'ast NullSafeMethodCall<'arena>, _context: &mut ()) {
        if let Some(root_expression_id) = get_root_expression_id(method_call.object) {
            self.assignment_map.entry(root_expression_id).or_default().insert(Word::from("isset"));
        }
    }

    fn walk_in_static_method_call(&mut self, _static_method_call: &'ast StaticMethodCall<'arena>, _context: &mut ()) {
        self.record_unfollowed_write();
    }

    fn walk_in_function_call(&mut self, function_call: &'ast FunctionCall<'arena>, _context: &mut ()) {
        if let Expression::Identifier(identifier) = function_call.function
            && let name = identifier.value().strip_prefix(b"\\").unwrap_or(identifier.value())
            && [b"extract".as_slice(), b"call_user_func", b"call_user_func_array"]
                .iter()
                .any(|function| name.eq_ignore_ascii_case(function))
        {
            self.record_unfollowed_write();
        }
    }

    fn walk_in_construct(&mut self, construct: &'ast Construct<'arena>, _context: &mut ()) {
        if matches!(
            construct,
            Construct::Include(_) | Construct::IncludeOnce(_) | Construct::Require(_) | Construct::RequireOnce(_)
        ) {
            self.record_unfollowed_write();
        }
    }

    fn walk_in_pipe(&mut self, _pipe: &'ast Pipe<'arena>, _context: &mut ()) {
        self.record_unfollowed_write();
    }

    fn walk_out_method_partial_application(
        &mut self,
        method_partial_application: &'ast MethodPartialApplication<'arena>,
        _context: &mut (),
    ) {
        let root_expression_id = get_root_expression_id(method_partial_application.object);

        if let Some(root_expression_id) = root_expression_id {
            self.assignment_map.entry(root_expression_id).or_default().insert(Word::from("isset"));
        }
    }

    fn walk_in_unset(&mut self, unset: &'ast Unset<'arena>, _context: &mut ()) {
        for unset_value in &unset.values {
            let root_expression_id = get_root_expression_id(unset_value);

            if let Some(root_expression_id) = root_expression_id {
                self.assignment_map.entry(root_expression_id).or_default().insert(root_expression_id);
            }
        }
    }

    fn walk_in_foreach(&mut self, _foreach: &'ast Foreach<'arena>, _context: &mut ()) {
        self.contains_loop = true;
    }

    fn walk_in_for(&mut self, _for: &'ast For<'arena>, _context: &mut ()) {
        self.contains_loop = true;
    }

    fn walk_in_while(&mut self, _while: &'ast While<'arena>, _context: &mut ()) {
        self.contains_loop = true;
    }

    fn walk_in_do_while(&mut self, _do_while: &'ast DoWhile<'arena>, _context: &mut ()) {
        self.contains_loop = true;
    }

    // Prevent walking into closure and arrow function bodies
    fn walk_closure(&mut self, _closure: &'ast Closure<'arena>, _context: &mut ()) {}
    fn walk_arrow_function(&mut self, _arrow_function: &'ast ArrowFunction<'arena>, _context: &mut ()) {}
}
