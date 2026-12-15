use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::AnonymousClass;
use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::Array;
use mago_syntax::cst::ArrayAccess;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::ArrowFunction;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::AttributeList;
use mago_syntax::cst::Call;
use mago_syntax::cst::Class;
use mago_syntax::cst::ClassLikeConstant;
use mago_syntax::cst::Closure;
use mago_syntax::cst::Conditional;
use mago_syntax::cst::Constant;
use mago_syntax::cst::Declare;
use mago_syntax::cst::Enum;
use mago_syntax::cst::EnumCaseBackedItem;
use mago_syntax::cst::Expression;
use mago_syntax::cst::For;
use mago_syntax::cst::ForeachTarget;
use mago_syntax::cst::Function;
use mago_syntax::cst::FunctionLikeParameterDefaultValue;
use mago_syntax::cst::FunctionLikeParameterList;
use mago_syntax::cst::FunctionLikeReturnTypeHint;
use mago_syntax::cst::Global;
use mago_syntax::cst::Goto;
use mago_syntax::cst::Hint;
use mago_syntax::cst::Instantiation;
use mago_syntax::cst::Interface;
use mago_syntax::cst::List;
use mago_syntax::cst::Literal;
use mago_syntax::cst::Match;
use mago_syntax::cst::Namespace;
use mago_syntax::cst::PartialApplication;
use mago_syntax::cst::Pipe;
use mago_syntax::cst::Program;
use mago_syntax::cst::PropertyConcreteItem;
use mago_syntax::cst::Statement;
use mago_syntax::cst::Static;
use mago_syntax::cst::Switch;
use mago_syntax::cst::Trait;
use mago_syntax::cst::TraitUseAliasAdaptation;
use mago_syntax::cst::Try;
use mago_syntax::cst::UnaryPostfix;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Unset;
use mago_syntax::walker::Walker;

use crate::internal::context::Context;

pub mod checker;
pub mod consts;
pub mod context;

#[derive(Clone, Debug)]
pub struct CheckingWalker;

impl<'ast, 'arena> Walker<'ast, 'arena, Context<'_, 'ast, 'arena>> for CheckingWalker {
    #[inline]
    fn walk_in_statement(&self, statement: &'ast Statement<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.ancestors.push(statement.span());

        if let Statement::Expression(expression_statement) = statement
            && checker::expression::is_void_cast(expression_statement.expression)
        {
            context.statement_void_casts.push(expression_statement.expression.span());
        }
    }

    #[inline]
    fn walk_in_for(&self, r#for: &'ast For<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        for expression in r#for.initializations.iter().chain(r#for.conditions.iter()).chain(r#for.increments.iter()) {
            if checker::expression::is_void_cast(expression) {
                context.statement_void_casts.push(expression.span());
            }
        }
    }

    #[inline]
    fn walk_in_expression(&self, expression: &'ast Expression<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.ancestors.push(expression.span());

        checker::expression::check_for_clone_with(expression, context);
        checker::expression::check_void_cast_position(expression, context);
    }

    #[inline]
    fn walk_in_instantiation(
        &self,
        instantiation: &'ast Instantiation<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::expression::check_instantiation_class_reference(instantiation, context);
    }

    #[inline]
    fn walk_out_statement(&self, _statement: &'ast Statement<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.ancestors.pop();
    }

    #[inline]
    fn walk_out_expression(&self, _expression: &'ast Expression<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.ancestors.pop();
    }

    #[inline]
    fn walk_in_program(&self, program: &'ast Program<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::statement::check_top_level_statements(program, context);
    }

    #[inline]
    fn walk_in_declare(&self, declare: &Declare<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::statement::check_declare(declare, context);
    }

    #[inline]
    fn walk_in_namespace(&self, namespace: &Namespace<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::statement::check_namespace(namespace, context);
    }

    #[inline]
    fn walk_in_hint(&self, hint: &Hint<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.hint_depth += 1;
        checker::hint::check_hint(hint, context);
    }

    #[inline]
    fn walk_out_hint(&self, _hint: &Hint, context: &mut Context<'_, 'ast, 'arena>) {
        context.hint_depth -= 1;
    }

    #[inline]
    fn walk_in_try(&self, r#try: &Try<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::r#try::check_try(r#try, context);
    }

    #[inline]
    fn walk_in_class(&self, class: &'ast Class<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::class_like::check_class(class, context);
    }

    #[inline]
    fn walk_in_interface(&self, interface: &'ast Interface<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::class_like::check_interface(interface, context);
    }

    #[inline]
    fn walk_in_trait(&self, r#trait: &'ast Trait<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::class_like::check_trait(r#trait, context);
    }

    #[inline]
    fn walk_in_trait_use_alias_adaptation(
        &self,
        trait_use_alias_adaptation: &'ast TraitUseAliasAdaptation<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::class_like::check_trait_use_alias_adaptation(trait_use_alias_adaptation, context);
    }

    #[inline]
    fn walk_in_enum(&self, r#enum: &'ast Enum<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::class_like::check_enum(r#enum, context);
    }

    #[inline]
    fn walk_in_anonymous_class(
        &self,
        anonymous_class: &'ast AnonymousClass<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::class_like::check_anonymous_class(anonymous_class, context);
    }

    #[inline]
    fn walk_in_function(&self, function: &'ast Function<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::function_like::check_function(function, context);
    }

    #[inline]
    fn walk_in_attribute_list(
        &self,
        attribute_list: &'ast AttributeList<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.push(true);

        checker::attribute::check_attribute_list(attribute_list, context);
    }

    #[inline]
    fn walk_out_attribute_list(
        &self,
        _attribute_list: &'ast AttributeList<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_global(&self, global: &'ast Global<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::statement::check_global(global, context);
    }

    #[inline]
    fn walk_in_static(&self, r#static: &'ast Static<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.constant_expressions.push(true);

        checker::statement::check_static(r#static, context);
    }

    #[inline]
    fn walk_out_static(&self, _static: &'ast Static<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_unset(&self, unset: &'ast Unset<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::statement::check_unset(unset, context);
    }

    #[inline]
    fn walk_in_goto(&self, goto: &'ast Goto<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::statement::check_goto(goto, context);
    }

    #[inline]
    fn walk_in_argument_list(
        &self,
        argument_list: &'ast ArgumentList<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::argument::check_argument_list(argument_list, context);
    }

    #[inline]
    fn walk_in_closure(&self, closure: &'ast Closure<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.constant_expressions.push(false);

        checker::function_like::check_closure(closure, context);
    }

    #[inline]
    fn walk_out_closure(&self, _closure: &'ast Closure<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_arrow_function(
        &self,
        arrow_function: &'ast ArrowFunction<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.push(false);

        checker::function_like::check_arrow_function(arrow_function, context);
    }

    #[inline]
    fn walk_out_arrow_function(
        &self,
        _arrow_function: &'ast ArrowFunction<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_function_like_parameter_list(
        &self,
        function_like_parameter_list: &'ast FunctionLikeParameterList<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::function_like::check_parameter_list(function_like_parameter_list, context);
    }

    #[inline]
    fn walk_in_match(&self, r#match: &'ast Match<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::control_flow::check_match(r#match, context);
    }

    #[inline]
    fn walk_in_switch(&self, switch: &'ast Switch<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::control_flow::check_switch(switch, context);
    }

    #[inline]
    fn walk_in_assignment(&self, assignment: &'ast Assignment<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::assignment::check_assignment(assignment, context);
    }

    #[inline]
    fn walk_in_function_like_return_type_hint(
        &self,
        function_like_return_type_hint: &'ast FunctionLikeReturnTypeHint<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::function_like::check_return_type_hint(function_like_return_type_hint, context);
    }

    #[inline]
    fn walk_in_partial_application(
        &self,
        partial_application: &'ast PartialApplication<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::partial_application::check_partial_application(partial_application, context);
    }

    #[inline]
    fn walk_in_list(&self, list: &'ast List<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::array::check_list(list, context);
    }

    #[inline]
    fn walk_in_foreach_target(
        &self,
        foreach_target: &'ast ForeachTarget<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::array::check_destructuring_target(foreach_target.value(), context);
    }

    fn walk_in_call(&self, call: &'ast Call<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::call::check_call(call, context);
    }

    #[inline]
    fn walk_in_access(&self, access: &'ast Access<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::access::check_access(access, context);
    }

    #[inline]
    fn walk_in_array_access(&self, array_access: &'ast ArrayAccess<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::expression::check_array_access(array_access, context);
    }

    #[inline]
    fn walk_in_unary_prefix(&self, unary_prefix: &'ast UnaryPrefix<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        if unary_prefix.operator.is_increment_or_decrement() {
            checker::globals::check_globals_write(unary_prefix.operand, context);
        }
    }

    #[inline]
    fn walk_in_unary_postfix(
        &self,
        unary_postfix: &'ast UnaryPostfix<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::globals::check_globals_write(unary_postfix.operand, context);
    }

    #[inline]
    fn walk_in_array(&self, array: &'ast Array<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        for element in array.elements.iter() {
            match element {
                ArrayElement::KeyValue(key_value) => {
                    checker::globals::check_globals_array_item(key_value.value, context)
                }
                ArrayElement::Value(value) => checker::globals::check_globals_array_item(value.value, context),
                _ => {}
            }
        }
    }

    #[inline]
    fn walk_in_unary_prefix_operator(
        &self,
        unary_prefix_operator: &'ast UnaryPrefixOperator<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        checker::expression::check_unary_prefix_operator(unary_prefix_operator, context);
    }

    #[inline]
    fn walk_literal_expression(&self, literal_expression: &'ast Literal, context: &mut Context<'_, 'ast, 'arena>) {
        checker::literal::check_literal(literal_expression, context);
    }

    #[inline]
    fn walk_in_constant(&self, constant: &'ast Constant<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.constant_expressions.push(true);

        checker::constant::check_constant(constant, context);
    }

    #[inline]
    fn walk_out_constant(&self, _constant: &'ast Constant<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_class_like_constant(
        &self,
        _class_like_constant: &'ast ClassLikeConstant<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.push(true);
    }

    #[inline]
    fn walk_out_class_like_constant(
        &self,
        _class_like_constant: &'ast ClassLikeConstant<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_property_concrete_item(
        &self,
        _property_concrete_item: &'ast PropertyConcreteItem<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.push(true);
    }

    #[inline]
    fn walk_out_property_concrete_item(
        &self,
        _property_concrete_item: &'ast PropertyConcreteItem<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_function_like_parameter_default_value(
        &self,
        _function_like_parameter_default_value: &'ast FunctionLikeParameterDefaultValue<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.push(true);
    }

    #[inline]
    fn walk_out_function_like_parameter_default_value(
        &self,
        _function_like_parameter_default_value: &'ast FunctionLikeParameterDefaultValue<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_enum_case_backed_item(
        &self,
        _enum_case_backed_item: &'ast EnumCaseBackedItem<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.push(true);
    }

    #[inline]
    fn walk_out_enum_case_backed_item(
        &self,
        _enum_case_backed_item: &'ast EnumCaseBackedItem<'arena>,
        context: &mut Context<'_, 'ast, 'arena>,
    ) {
        context.constant_expressions.pop();
    }

    #[inline]
    fn walk_in_conditional(&self, conditional: &'ast Conditional<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::expression::check_conditional(conditional, context);
    }

    fn walk_in_pipe(&self, pipe: &'ast Pipe<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
        checker::pipe::check_pipe(pipe, context);
    }
}
