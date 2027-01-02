use mago_allocator::Arena;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::cast::cast_atomic_to_callable;
use mago_names::kind::NameKind;
use mago_names::scope::NamespaceScope;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::comments::docblock::PrecedingDocblocks;
use mago_syntax::cst::Argument;
use mago_syntax::cst::Call;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::CompositeString;
use mago_syntax::cst::DeclareBody;
use mago_syntax::cst::Expression;
use mago_syntax::cst::ExpressionStatement;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::Instantiation;
use mago_syntax::cst::Node;
use mago_syntax::cst::PartialArgument;
use mago_syntax::cst::Statement;
use mago_syntax::cst::StaticMethodCall;
use mago_word::Word;
use mago_word::word;

use crate::Context;
use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::plugin::HookAction;
use crate::plugin::context::HookContext;
use crate::utils::docblock::populate_docblock_variables;
use crate::utils::docblock::populate_docblock_variables_excluding;
use crate::utils::docblock::populate_docblock_variables_keeping;
use crate::utils::expression::expression_has_observable_side_effect;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_function_like_id_from_call;
use crate::utils::misc::is_count_function;
use crate::utils::misc::may_count_with_side_effects;
use crate::utils::misc::unwrap_expression;

pub mod attributes;
pub mod class_like;
pub mod constant;
pub mod echo;
pub mod function_like;
pub mod global;
pub mod r#if;
pub mod r#loop;
pub mod r#return;
pub mod r#static;
pub mod switch;
pub mod r#try;
pub mod unset;
pub mod use_statement;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Statement<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let last_statement_span = context.statement_span;
        context.statement_span = self.span();
        artifacts.record_variable_definedness(Node::Statement(self), block_context);

        // Call plugin before_statement hooks
        if context.plugin_registry.has_statement_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            if context.plugin_registry.before_statement(self, &mut hook_context)? == HookAction::Skip {
                for reported in hook_context.take_issues() {
                    context.collector.report_with_code(reported.code, reported.issue);
                }

                context.statement_span = last_statement_span;
                return Ok(());
            }

            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        // For assignment statements, we populate all @var annotations except the one
        // for the assignment target variable. The assignment analyzer handles that one
        // to support the pattern: /** @var Type */ $var = something();
        if PrecedingDocblocks::new(context.comments, context.statement_span.start.offset).next().is_some() {
            if let Statement::Expression(ExpressionStatement { expression, .. }) = self
                && let Some(target_var) = get_block_expression_id(expression, context, block_context)
            {
                populate_docblock_variables_excluding(
                    context,
                    block_context,
                    artifacts,
                    true, // override existing for non-target variables
                    &[target_var],
                );
            } else if let Statement::Expression(ExpressionStatement {
                expression: Expression::Assignment(assignment),
                ..
            }) = self
                && matches!(assignment.lhs, Expression::Array(_) | Expression::LegacyArray(_) | Expression::List(_))
            {
                let targets = Node::Expression(assignment.lhs).filter_map(|node| match node {
                    Node::DirectVariable(variable) => Some(word(variable.name)),
                    _ => None,
                });

                populate_docblock_variables_excluding(context, block_context, artifacts, true, &targets);
            } else if let Statement::Foreach(foreach) = self {
                let loop_variables = Node::ForeachTarget(&foreach.target).filter_map(|node| match node {
                    Node::DirectVariable(variable) => Some(word(variable.name)),
                    _ => None,
                });

                populate_docblock_variables_keeping(context, block_context, artifacts, &loop_variables);
            } else {
                populate_docblock_variables(context, block_context, artifacts, true);
            }
        }

        let result = match self {
            Statement::Declare(declare) => match &declare.body {
                DeclareBody::Statement(statement) => statement.analyze(context, block_context, artifacts),
                DeclareBody::ColonDelimited(body) => {
                    analyze_statements(body.statements.as_slice(), context, block_context, artifacts)
                }
            },
            Statement::Inline(_)
            | Statement::OpeningTag(_)
            | Statement::Noop(_)
            | Statement::ClosingTag(_)
            | Statement::HaltCompiler(_) => {
                // ignore
                Ok(())
            }
            Statement::Goto(_) | Statement::Label(_) => {
                // not supported, unlikely to be supported
                Ok(())
            }
            Statement::Use(r#use) => {
                context.scope.populate_from_use(r#use);
                if context.settings.check_use_statements {
                    r#use.analyze(context, block_context, artifacts)?;
                }
                if context.settings.check_name_casing {
                    crate::utils::casing::check_use_statement_casing(context, r#use);
                }

                Ok(())
            }
            Statement::Namespace(namespace) => {
                match &namespace.name {
                    Some(name) => {
                        context.scope = NamespaceScope::for_namespace(name.value());
                    }
                    None => {
                        context.scope = NamespaceScope::global();
                    }
                }

                analyze_statements(namespace.statements().as_slice(), context, block_context, artifacts)
            }
            Statement::Class(class) => {
                let class_name = context.resolved_names.get(&class.name);

                context.scope.add(NameKind::Default, class_name, &None::<&str>);

                class.analyze(context, block_context, artifacts)
            }
            Statement::Interface(interface) => {
                let interface_name = context.resolved_names.get(&interface.name);

                context.scope.add(NameKind::Default, interface_name, &None::<&str>);

                interface.analyze(context, block_context, artifacts)
            }
            Statement::Trait(r#trait) => {
                let trait_name = context.resolved_names.get(&r#trait.name);

                context.scope.add(NameKind::Default, trait_name, &None::<&str>);

                r#trait.analyze(context, block_context, artifacts)
            }
            Statement::Enum(r#enum) => {
                let enum_name = context.resolved_names.get(&r#enum.name);

                context.scope.add(NameKind::Default, enum_name, &None::<&str>);

                r#enum.analyze(context, block_context, artifacts)
            }
            Statement::Constant(constant) => {
                for item in &constant.items {
                    let constant_item_name = context.resolved_names.get(&item.name);

                    context.scope.add(NameKind::Constant, constant_item_name, &None::<&str>);
                }

                constant.analyze(context, block_context, artifacts)
            }
            Statement::Function(function) => {
                let function_name = context.resolved_names.get(&function.name);

                context.scope.add(NameKind::Function, function_name, &None::<&str>);

                function.analyze(context, block_context, artifacts)
            }
            Statement::Block(block) => {
                analyze_statements(block.statements.as_slice(), context, block_context, artifacts)
            }
            Statement::Expression(expression) => expression.expression.analyze(context, block_context, artifacts),
            Statement::Try(r#try) => r#try.analyze(context, block_context, artifacts),
            Statement::Foreach(_) | Statement::For(_) | Statement::While(_) | Statement::DoWhile(_) => {
                r#loop::memo::analyze_loop(
                    self,
                    context,
                    block_context,
                    artifacts,
                    |context, block_context, artifacts| match self {
                        Statement::Foreach(foreach) => foreach.analyze(context, block_context, artifacts),
                        Statement::For(r#for) => r#for.analyze(context, block_context, artifacts),
                        Statement::While(r#while) => r#while.analyze(context, block_context, artifacts),
                        Statement::DoWhile(do_while) => do_while.analyze(context, block_context, artifacts),
                        _ => Ok(()),
                    },
                )
            }
            Statement::Continue(r#continue) => r#continue.analyze(context, block_context, artifacts),
            Statement::Break(r#break) => r#break.analyze(context, block_context, artifacts),
            Statement::If(r#if) => r#if.analyze(context, block_context, artifacts),
            Statement::Return(r#return) => r#return.analyze(context, block_context, artifacts),
            Statement::Echo(echo) => echo.analyze(context, block_context, artifacts),
            Statement::EchoTag(echo) => echo.analyze(context, block_context, artifacts),
            Statement::Global(global) => global.analyze(context, block_context, artifacts),
            Statement::Static(r#static) => r#static.analyze(context, block_context, artifacts),
            Statement::Unset(unset) => unset.analyze(context, block_context, artifacts),
            Statement::Switch(r#switch) => r#switch.analyze(context, block_context, artifacts),
            #[allow(clippy::unreachable)]
            _ => unreachable!("A statement variant was not handled in analyzer: {self:?}"),
        };

        result?;

        if let Statement::Expression(expression) = self
            && context.settings.find_unused_expressions
        {
            detect_unused_statement_expressions(expression.expression, self, context, block_context, artifacts);
        }

        // Call plugin after_statement hooks
        if context.plugin_registry.has_statement_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.after_statement(self, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        context.statement_span = last_statement_span;
        block_context.conditionally_referenced_variable_ids.clear();

        artifacts.record_static_local_types(block_context, context.codebase, context.settings.combiner_options());

        Ok(())
    }
}

#[inline]
pub fn analyze_statements<'ctx, 'arena, A>(
    statements: &[Statement<'arena>],
    context: &mut Context<'ctx, 'arena, A>,
    block: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    for (index, statement) in statements.iter().enumerate() {
        if let Statement::Use(_) = statement
            && PrecedingDocblocks::new(context.comments, statement.span().start.offset).next().is_some()
        {
            for following in statements[index..].iter().map_while(|statement| match statement {
                Statement::Use(r#use) => Some(r#use),
                _ => None,
            }) {
                context.scope.populate_from_use(following);
            }
        }

        let is_declaration = statement.is_declaration();

        if block.flags.has_returned() {
            if context.settings.find_unused_expressions {
                let is_harmless = match &statement {
                    Statement::Break(_) => true,
                    Statement::Continue(_) => true,
                    Statement::Return(return_statement) => return_statement.value.is_none(),
                    _ => false,
                };

                if is_harmless {
                    context.collector.report_with_code(
                        IssueCode::UselessControlFlow,
                        Issue::help("This control flow is unnecessary")
                            .with_annotation(
                                Annotation::primary(statement.span()).with_message("This statement has no effect."),
                            )
                            .with_note("This statement is unreachable because the block has already returned.")
                            .with_help("Consider removing this statement as it does not do anything in this context."),
                    );
                } else if !is_declaration
                    && !matches!(statement, Statement::ClosingTag(_) | Statement::OpeningTag(_) | Statement::Noop(_))
                    && !matches!(statement, Statement::Inline(inline) if inline.value.iter().all(u8::is_ascii_whitespace))
                {
                    context.collector.report_with_code(
                        IssueCode::UnevaluatedCode,
                        Issue::help("Unreachable code detected.")
                            .with_annotation(Annotation::primary(statement.span()).with_message("This code will never be executed."))
                            .with_note("Execution cannot reach this point due to preceding code (e.g., return, throw, break, continue, exit, or an infinite loop).")
                            .with_help("Consider removing this unreachable code."),
                    );
                }
            }

            if !is_declaration && !context.settings.analyze_dead_code {
                continue;
            }
        }

        statement.analyze(context, block, artifacts)?;
    }

    Ok(())
}

/// Checks statement expressions for unused results or lack of side effects.
fn detect_unused_statement_expressions<'ast, 'arena, A>(
    expression: &'ast Expression<'arena>,
    statement: &'ast Statement<'arena>,
    context: &mut Context<'_, 'arena, A>,
    block_context: &BlockContext<'_>,
    artifacts: &AnalysisArtifacts,
) where
    A: Arena,
{
    if let Some((issue_kind, name)) = has_unused_must_use(expression, context, block_context, artifacts) {
        context.collector.report_with_code(
            issue_kind,
            Issue::error(format!("The return value of '{name}' must be used."))
                .with_annotation(Annotation::primary(statement.span()).with_message("The result of this call is ignored"))
                .with_note(format!("The function or method '{name}' is marked with @must-use or #[NoDiscard], indicating its return value is important and should not be discarded."))
                .with_help("Assign the result to a variable, pass it to another function, or use it in an expression.")
        );

        return;
    }

    let useless_expression_message: &str = match expression {
        Expression::Literal(_) => "Evaluating a literal as a statement has no effect.",
        Expression::CompositeString(CompositeString::ShellExecute(_)) => return,
        Expression::CompositeString(_) => "Evaluating a string as a statement has no effect.",
        Expression::Array(_) | Expression::LegacyArray(_) | Expression::List(_) => {
            "Creating an array or list as a statement has no effect."
        }
        Expression::Variable(_) => "Accessing a variable as a statement has no effect.",
        Expression::ConstantAccess(_) => "Accessing a constant as a statement has no effect.",
        Expression::Identifier(_) => {
            "Using an identifier directly as a statement likely has no effect (perhaps a typo?)."
        }
        Expression::Access(_) => {
            "Accessing a property or constant as a statement might have no effect (unless it's meant to trigger a magic method call)."
        }
        Expression::AnonymousClass(anonymous_class) => {
            let Some(class_like) = context.codebase.get_anonymous_class(context.source_file, expression.span()) else {
                return;
            };

            let arguments = anonymous_class.argument_list.iter().flat_map(|list| list.arguments.iter());
            if arguments.clone().any(|argument| argument.value().is_none())
                || !discarded_object_has_no_effect(
                    class_like,
                    arguments.filter_map(PartialArgument::value),
                    context,
                    artifacts,
                )
            {
                return;
            }

            "Defining an anonymous class without assigning it has no effect."
        }
        Expression::Instantiation(Instantiation {
            class: Expression::Identifier(class_name), argument_list, ..
        }) => {
            let Some(class_like) = context.codebase.get_class_like(context.resolved_names.get(class_name)) else {
                return;
            };

            if !class_like.kind.is_class()
                || class_like.flags.is_abstract()
                || !discarded_object_has_no_effect(
                    class_like,
                    argument_list.iter().flat_map(|list| list.arguments.iter()).map(Argument::value),
                    context,
                    artifacts,
                )
            {
                return;
            }

            "Creating an object without using it has no effect."
        }
        Expression::Closure(_) | Expression::ArrowFunction(_) | Expression::PartialApplication(_) => {
            "Defining a closure or arrow function without assigning or calling it has no effect."
        }
        Expression::Parent(_) | Expression::Static(_) | Expression::Self_(_) => {
            "Using 'parent', 'static', or 'self' directly as a statement has no effect."
        }
        Expression::MagicConstant(_) => "Evaluating a magic constant as a statement has no effect.",
        Expression::Binary(binary) => {
            if (binary.operator.is_null_coalesce() || binary.operator.is_logical())
                && (expression_has_observable_side_effect(binary.rhs)
                    || artifacts
                        .get_expression_type(binary.rhs)
                        .is_some_and(mago_codex::ttype::union::TUnion::is_never)
                    || call_may_have_observable_side_effect(binary.rhs, context, artifacts))
            {
                return;
            }

            "A binary operation used as a statement likely has no effect."
        }
        Expression::Call(Call::Function(FunctionCall { function, argument_list })) => {
            let Expression::Identifier(function_name) = function else {
                return;
            };

            let unqualified_name = function_name.value();
            let name = context.resolved_names.get(function_name);

            let Some(function) = context.codebase.get_function(name).or_else(|| {
                if function_name.is_local() && !context.resolved_names.is_imported(function_name) {
                    context.codebase.get_function(unqualified_name)
                } else {
                    None
                }
            }) else {
                return;
            };

            // If the function has side effects, we don't report it as useless.
            if !function.flags.is_pure() {
                return;
            }

            if is_count_function(function.name.as_bytes())
                && argument_list
                    .arguments
                    .first()
                    .and_then(|argument| artifacts.get_expression_type(argument.value()))
                    .is_some_and(|value_type| may_count_with_side_effects(context.codebase, value_type))
            {
                return;
            }

            // If the function does throw or has thrown types, we don't report it as useless.
            if !function.thrown_types.is_empty() || function.flags.has_throw() {
                return;
            }

            // If the function has parameters that are by reference, we don't report it as useless.
            if function.parameters.iter().any(|param| param.flags.is_by_reference()) {
                return;
            }

            "Calling a pure function without using its result has no effect (consider using the result or removing the call)."
        }
        _ => return,
    };

    context.collector.report_with_code(
        IssueCode::UnusedStatement,
        Issue::note("Expression has no effect as a statement")
            .with_annotation(Annotation::primary(expression.span()).with_message(useless_expression_message))
            .with_note("This expression does not produce a side effect or return value that is used.")
            .with_help(
                "To fix this, assign the value to a variable, return it, or remove the statement if it is truly unnecessary.",
            ),
    );
}

fn discarded_object_has_no_effect<'ast, 'arena, A>(
    class_like: &ClassLikeMetadata,
    mut arguments: impl Iterator<Item = &'ast Expression<'arena>>,
    context: &Context<'_, 'arena, A>,
    artifacts: &AnalysisArtifacts,
) -> bool
where
    A: Arena,
    'arena: 'ast,
{
    if class_like.appearing_method_ids.contains_key(&word("__destruct")) {
        return false;
    }

    let constructor_id = MethodIdentifier::new(class_like.name, word("__construct"));
    if let Some(constructor) = context.codebase.get_declaring_method_by_id(&constructor_id)
        && (!(constructor.flags.is_pure()
            || constructor.flags.is_mutation_free()
            || constructor.flags.is_external_mutation_free())
            || constructor.flags.has_throw()
            || !constructor.thrown_types.is_empty()
            || constructor.parameters.iter().any(|parameter| parameter.flags.is_by_reference()))
    {
        return false;
    }

    arguments.all(|argument| {
        !expression_has_observable_side_effect(argument)
            && !call_may_have_observable_side_effect(argument, context, artifacts)
    })
}

fn call_may_have_observable_side_effect<'arena, A>(
    expression: &Expression<'arena>,
    context: &Context<'_, 'arena, A>,
    artifacts: &AnalysisArtifacts,
) -> bool
where
    A: Arena,
{
    if let Expression::Parenthesized(parenthesized) = expression {
        return call_may_have_observable_side_effect(parenthesized.expression, context, artifacts);
    }

    let Expression::Call(call) = expression else {
        return false;
    };

    let Some(identifier) = get_function_like_id_from_call(call, context.resolved_names, &artifacts.expression_types)
    else {
        return true;
    };

    let Some(metadata) = context.codebase.get_function_like(&identifier) else {
        return true;
    };

    !metadata.flags.is_pure()
        || metadata.flags.has_throw()
        || !metadata.thrown_types.is_empty()
        || metadata.parameters.iter().any(|parameter| parameter.flags.is_by_reference())
}

/// Checks if an expression is a call to a `@must-use` function/method
/// and returns the appropriate issue kind and the name identifier if the result is unused.
fn has_unused_must_use<'arena, A>(
    expression: &Expression<'arena>,
    context: &Context<'_, 'arena, A>,
    block_context: &BlockContext<'_>,
    artifacts: &AnalysisArtifacts,
) -> Option<(IssueCode, Word)>
where
    A: Arena,
{
    let Expression::Call(call_expression) = unwrap_expression(expression) else {
        return None;
    };

    let check_target = |identifier| {
        let (code, name) = match identifier {
            FunctionLikeIdentifier::Function(name) | FunctionLikeIdentifier::Closure(name) => {
                (IssueCode::UnusedFunctionCall, name)
            }
            FunctionLikeIdentifier::Method(_, name) => (IssueCode::UnusedMethodCall, name),
        };

        let metadata = match identifier {
            FunctionLikeIdentifier::Method(class, method) => {
                context.codebase.get_declaring_method(class.as_bytes(), method.as_bytes())
            }
            identifier => context.codebase.get_function_like(&identifier),
        }?;
        let must_use = metadata.flags.must_use()
            || metadata.attributes.iter().any(|attr| attr.name.as_bytes().eq_ignore_ascii_case(b"NoDiscard"));

        must_use.then_some((code, name))
    };

    if let Some(identifier) =
        get_function_like_id_from_call(call_expression, context.resolved_names, &artifacts.expression_types)
    {
        return check_target(identifier);
    }

    if let Call::StaticMethod(StaticMethodCall { class, method: ClassLikeMemberSelector::Identifier(method), .. }) =
        call_expression
    {
        let class_like = block_context.scope.get_class_like()?;
        let class_name = match class {
            Expression::Self_(_) | Expression::Static(_) => class_like.original_name,
            Expression::Parent(_) => class_like.direct_parent_class?,
            _ => return None,
        };

        return check_target(FunctionLikeIdentifier::Method(class_name, word(method.value)));
    }

    let Call::Function(FunctionCall { function, .. }) = call_expression else {
        return None;
    };

    artifacts.get_expression_type(function)?.types.iter().find_map(|atomic| {
        let callable = cast_atomic_to_callable(atomic, context.codebase, None)?;
        let identifier = match callable.as_ref() {
            TCallable::Alias(identifier) => *identifier,
            TCallable::Signature(signature) => signature.get_source()?,
        };

        check_target(identifier)
    })
}
