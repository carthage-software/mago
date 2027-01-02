use mago_allocator::Arena;
use std::rc::Rc;

use mago_codex::context::ScopeContext;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::expander::expand_union;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::wrap_atomic;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::HookedProperty;
use mago_syntax::cst::PlainProperty;
use mago_syntax::cst::Property;
use mago_syntax::cst::PropertyConcreteItem;
use mago_syntax::cst::PropertyHook;
use mago_syntax::cst::PropertyHookBody;
use mago_syntax::cst::PropertyHookConcreteBody;
use mago_syntax::cst::PropertyItem;
use mago_word::Word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::statement::analyze_statements;
use crate::statement::attributes::AttributeTarget;
use crate::statement::attributes::analyze_attributes;
use crate::statement::function_like::ThrowingScope;
use crate::statement::function_like::add_properties_to_context;
use crate::statement::function_like::check_thrown_types;
use crate::statement::function_like::check_type_metadata;
use crate::statement::function_like::get_this_type;
use crate::statement::r#return::handle_return_value;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Property<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        match self {
            Property::Plain(plain) => plain.analyze(context, block_context, artifacts),
            Property::Hooked(hooked) => hooked.analyze(context, block_context, artifacts),
        }
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for PlainProperty<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_attributes(
            context,
            block_context,
            artifacts,
            self.attribute_lists.as_slice(),
            AttributeTarget::Property,
        )?;

        for item in &self.items {
            item.analyze(context, block_context, artifacts)?;
        }

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for PropertyItem<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        if let PropertyItem::Concrete(property_concrete_item) = self {
            property_concrete_item.analyze(context, block_context, artifacts)?;
        }

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for PropertyConcreteItem<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        self.value.analyze(context, block_context, artifacts)?;

        if let Some(class_metadata) = block_context.scope.get_class_like()
            && let Some(property_metadata) = class_metadata.properties.get(&word(self.variable.name))
            && let Some(declared_type_metadata) = property_metadata.type_metadata.as_ref()
            && !declared_type_metadata.type_union.is_mixed()
            && !declared_type_metadata.type_union.has_template_types()
            && !declared_type_metadata.type_union.is_generic_parameter()
            && let Some(value_type) = artifacts.get_expression_type(&self.value)
            && !value_type.is_never()
        {
            let mut declared_type = declared_type_metadata.type_union.clone();
            expand_union(
                context.codebase,
                &mut declared_type,
                &TypeExpansionOptions {
                    self_class: Some(class_metadata.original_name),
                    static_class_type: StaticClassType::Name(class_metadata.original_name),
                    ..Default::default()
                },
            );

            let mut comparison_result = ComparisonResult::new();
            if !union_comparator::is_contained_by(
                context.codebase,
                value_type,
                &declared_type,
                true,
                true,
                false,
                &mut comparison_result,
            ) {
                let value_type_str = value_type.get_id();
                let declared_type_str = declared_type.get_id();
                let class_name = class_metadata.original_name;
                let property_name = mago_bytes::BytesDisplay(self.variable.name);

                let issue = Issue::error(format!(
                    "Default value for property `{class_name}::{property_name}` is not assignable to its declared type."
                ))
                .with_annotation(
                    Annotation::primary(self.value.span())
                        .with_message(format!("This default value has type `{value_type_str}`")),
                )
                .with_annotation(
                    Annotation::secondary(declared_type_metadata.span)
                        .with_message(format!("Property is declared with type `{declared_type_str}`")),
                )
                .with_note("A property's default value must be assignable to the property's declared type.")
                .with_help("Change the default value to match the declared type, or update the property type to accept the default.");

                context.collector.report_with_code(IssueCode::InvalidPropertyDefaultValue, issue);
            }
        }

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for HookedProperty<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_attributes(
            context,
            block_context,
            artifacts,
            self.attribute_lists.as_slice(),
            AttributeTarget::Property,
        )?;
        self.item.analyze(context, block_context, artifacts)?;

        let property_name = word(self.item.variable().name);
        for hook in &self.hook_list.hooks {
            analyze_property_hook(hook, property_name, context, block_context, artifacts)?;
        }

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for PropertyHook<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_property_hook(self, word(""), context, block_context, artifacts)
    }
}

pub(crate) fn analyze_property_hook<'ctx, 'arena, A>(
    hook: &PropertyHook<'arena>,
    property_name: mago_word::Word,
    context: &mut Context<'ctx, 'arena, A>,
    parent_block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    analyze_attributes(
        context,
        parent_block_context,
        artifacts,
        hook.attribute_lists.as_slice(),
        AttributeTarget::Method,
    )?;

    for parameter in hook.parameter_list.iter().flat_map(|parameter_list| parameter_list.parameters.iter()) {
        analyze_attributes(
            context,
            parent_block_context,
            artifacts,
            parameter.attribute_lists.as_slice(),
            AttributeTarget::Parameter,
        )?;
    }

    let hook_metadata = parent_block_context
        .scope
        .get_class_like()
        .and_then(|class_like| class_like.properties.get(&property_name))
        .and_then(|property| property.hooks.get(&word(hook.name.value)));

    if let Some(hook_metadata) = hook_metadata {
        if let Some(return_type) = &hook_metadata.return_type_metadata {
            check_type_metadata(context, return_type);
        }

        if let Some(param) = &hook_metadata.parameter
            && let Some(param_type) = param.get_type_metadata()
        {
            check_type_metadata(context, param_type);

            if let Some(docblock_type) = &param.overruled_docblock_type {
                check_type_metadata(context, docblock_type);
            }

            if param_type.from_docblock
                && let Some(param_type_decl) = param.get_type_declaration_metadata()
            {
                check_type_metadata(context, param_type_decl);
            }
        }
    }

    let PropertyHookBody::Concrete(body) = &hook.body else {
        return Ok(());
    };

    let mut scope = ScopeContext::new(parent_block_context.scope.get_reference_origin());
    scope.set_class_like(parent_block_context.scope.get_class_like());
    scope.set_static(false);

    if let Some(hook_metadata) = hook_metadata {
        scope.set_property_hook(Some((property_name, hook_metadata)));
    }

    let mut previous_type_resolution_context = std::mem::replace(
        &mut context.type_resolution_context,
        hook_metadata.and_then(|hook| hook.type_resolution_context.clone()).unwrap_or_default(),
    );

    let mut hook_block_context = BlockContext::new(scope, context.settings.register_super_globals);

    if let Some(class_like_metadata) = parent_block_context.scope.get_class_like() {
        hook_block_context.locals.insert(
            Word::from("$this"),
            Rc::new(wrap_atomic(TAtomic::Object(get_this_type(context, class_like_metadata, None, &mut Vec::new())))),
        );

        add_properties_to_context(context, &mut hook_block_context, class_like_metadata, None)?;
    }

    if hook.name.value == b"set" {
        let value_type = get_value_type_for_set_hook(property_name, parent_block_context);
        let param_name = hook
            .parameter_list
            .as_ref()
            .and_then(|p| p.parameters.first())
            .map_or_else(|| word(b"$value"), |p| word(p.variable.name));

        hook_block_context.locals.insert(param_name, Rc::new(value_type));
    }

    match body {
        PropertyHookConcreteBody::Block(block) => {
            analyze_statements(block.statements.as_slice(), context, &mut hook_block_context, artifacts)?;

            if hook.name.value == b"get"
                && !hook_block_context.flags.has_returned()
                && let Some(class_like) = parent_block_context.scope.get_class_like()
                && let Some(property) = class_like.properties.get(&property_name)
                && let Some(declaration) = &property.type_declaration_metadata
            {
                let property_type = declaration.type_union.get_id();

                context.collector.report_with_code(
                    IssueCode::MissingReturnStatement,
                    Issue::error(format!(
                        "Missing return statement in property hook `{}::{property_name}::get`",
                        class_like.original_name
                    ))
                    .with_annotation(
                        Annotation::primary(hook.name.span())
                            .with_message(format!("This hook must return '{property_type}'...")),
                    )
                    .with_annotation(
                        Annotation::secondary(block.span())
                            .with_message("...but this path can exit without returning a value."),
                    )
                    .with_note("PHP throws a `TypeError` when a typed get hook returns nothing.")
                    .with_help(format!("Return a value of type '{property_type}' on every path.")),
                );
            }
        }
        PropertyHookConcreteBody::Expression(expr_body) => {
            expr_body.expression.analyze(context, &mut hook_block_context, artifacts)?;

            if hook.name.value == b"set"
                && let Some(class_like) = parent_block_context.scope.get_class_like()
                && let Some(type_metadata) =
                    class_like.properties.get(&property_name).and_then(|property| property.type_metadata.as_ref())
                && !type_metadata.type_union.is_mixed()
                && !type_metadata.type_union.has_template_types()
                && let Some(value_type) = artifacts.get_expression_type(&expr_body.expression)
                && !value_type.is_mixed()
                && !value_type.is_never()
            {
                let mut property_type = type_metadata.type_union.clone();
                expand_union(
                    context.codebase,
                    &mut property_type,
                    &TypeExpansionOptions {
                        self_class: Some(class_like.original_name),
                        static_class_type: StaticClassType::Name(class_like.original_name),
                        ..Default::default()
                    },
                );

                let mut comparison_result = ComparisonResult::new();
                if !union_comparator::is_contained_by(
                    context.codebase,
                    value_type,
                    &property_type,
                    false,
                    false,
                    false,
                    &mut comparison_result,
                ) && comparison_result.type_coerced != Some(true)
                {
                    let value_type_str = value_type.get_id();
                    let property_type_str = property_type.get_id();

                    context.collector.report_with_code(
                        IssueCode::InvalidPropertyAssignmentValue,
                        Issue::error(format!(
                            "Invalid type for property `{}::{property_name}`: expected `{property_type_str}`, but got `{value_type_str}`.",
                            class_like.original_name
                        ))
                        .with_annotation(
                            Annotation::primary(expr_body.expression.span())
                                .with_message(format!("This expression has type `{value_type_str}`")),
                        )
                        .with_annotation(
                            Annotation::secondary(type_metadata.span)
                                .with_message(format!("The property is declared with type `{property_type_str}`")),
                        )
                        .with_note("The short `set => expression;` form assigns the expression to the property.")
                        .with_help("Change the expression to match the property's type, or update the property's type."),
                    );
                }
            }

            if hook.name.value == b"get" {
                let value_type = artifacts
                    .get_rc_expression_type(&expr_body.expression)
                    .cloned()
                    .unwrap_or_else(|| Rc::new(get_mixed()));

                handle_return_value(
                    context,
                    &mut hook_block_context,
                    artifacts,
                    Some(expr_body.expression),
                    value_type,
                    expr_body.expression.span(),
                );
            }
        }
    }

    if let Some(hook_metadata) = hook_metadata
        && let Some(class_like) = parent_block_context.scope.get_class_like()
    {
        check_thrown_types(
            context,
            &hook_block_context,
            artifacts,
            ThrowingScope::PropertyHook(class_like, property_name, hook_metadata),
        );
    }

    std::mem::swap(&mut context.type_resolution_context, &mut previous_type_resolution_context);

    Ok(())
}

fn get_value_type_for_set_hook(
    property_name: mago_word::Word,
    block_context: &BlockContext<'_>,
) -> mago_codex::ttype::union::TUnion {
    let Some(class_like) = block_context.scope.get_class_like() else {
        return get_mixed();
    };
    let Some(property) = class_like.properties.get(&property_name) else {
        return get_mixed();
    };

    if let Some(hook) = property.hooks.get(&word("set"))
        && let Some(param) = &hook.parameter
        && let Some(type_metadata) = param.get_type_metadata()
    {
        return type_metadata.type_union.clone();
    }

    property.type_metadata.as_ref().map_or_else(get_mixed, |t| t.type_union.clone())
}
