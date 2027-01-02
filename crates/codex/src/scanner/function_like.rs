use mago_allocator::Arena;
use mago_names::kind::NameKind;
use mago_names::scope::NamespaceScope;
use mago_phpdoc_syntax::cst::AssertPattern;
use mago_phpdoc_syntax::cst::AssertSubject;
use mago_phpdoc_syntax::cst::AssertTagValue;
use mago_phpdoc_syntax::cst::Element;
use mago_phpdoc_syntax::cst::TagValue;
use mago_phpdoc_syntax::cst::TextSegment;
use mago_phpdoc_syntax::cst::r#type::Type;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Access;
use mago_syntax::cst::ArrowFunction;
use mago_syntax::cst::AssignmentOperator;
use mago_syntax::cst::Block;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Closure;
use mago_syntax::cst::Expression;
use mago_syntax::cst::ExpressionStatement;
use mago_syntax::cst::ForBody;
use mago_syntax::cst::ForeachBody;
use mago_syntax::cst::Function;
use mago_syntax::cst::IfBody;
use mago_syntax::cst::Literal;
use mago_syntax::cst::Method;
use mago_syntax::cst::MethodBody;
use mago_syntax::cst::ModifierSequenceExt;
use mago_syntax::cst::PropertyAccess;
use mago_syntax::cst::Statement;
use mago_syntax::cst::SwitchBody;
use mago_syntax::cst::SwitchCase;
use mago_syntax::cst::Variable;
use mago_syntax::cst::WhileBody;
use mago_syntax::utils;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::ascii_lowercase_word;
use mago_word::concat_word;
use mago_word::word;

use crate::assertion::Assertion;
use crate::issue::ScanningIssueKind;
use crate::metadata::class_like::ClassLikeMetadata;
use crate::metadata::constant::ConstantMetadata;
use crate::metadata::flags::MetadataFlags;
use crate::metadata::function_like::FunctionLikeKind;
use crate::metadata::function_like::FunctionLikeMetadata;
use crate::metadata::function_like::MethodMetadata;
use crate::metadata::ttype::TypeMetadata;
use crate::misc::GenericParent;
use crate::scanner::Context;
use crate::scanner::assertion_inference::infer_assertions_from_block_body;
use crate::scanner::assertion_inference::infer_assertions_from_expression_body;
use crate::scanner::attribute::scan_attribute_lists;
use crate::scanner::bound_names_itself;
use crate::scanner::docblock::apply_function_like_metadata_flag;
use crate::scanner::docblock::assertion_subject_word;
use crate::scanner::docblock::find_most_trusted_tag;
use crate::scanner::docblock::for_each_tag_by_ascending_trust;
use crate::scanner::docblock::parse_docblock;
use crate::scanner::docblock::parse_docblock_trivia;
use crate::scanner::docblock::scan_type_alias;
use crate::scanner::parameter::scan_function_like_parameter;
use crate::scanner::parameter::scan_function_like_parameter_with_constants;
use crate::scanner::ttype::get_type_metadata_from_hint;
use crate::scanner::ttype::get_type_metadata_from_type;
use crate::scanner::ttype::lies_outside_native;
use crate::scanner::ttype::merge_return_type_with_native;
use crate::scanner::ttype::merge_type_preserving_nullability;
use crate::scanner::typing_error_issue;
use crate::scanner::version_claim::evaluate_version_attributes;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::derived::TDerived;
use crate::ttype::atomic::derived::intersection::TDerivedIntersection;
use crate::ttype::atomic::mixed::TMixed;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::builder;
use crate::ttype::builder::reject_unresolvable_tag_variable;
use crate::ttype::get_empty;
use crate::ttype::get_mixed;
use crate::ttype::get_string;
use crate::ttype::resolution::TypeResolutionContext;
use crate::ttype::template::GenericTemplate;
use crate::ttype::union::TUnion;
use crate::visibility::Visibility;
use mago_database::file::FileType;

fn only_assigns_properties(constructor: &Method<'_>, body: &Block<'_>) -> bool {
    constructor.parameter_list.parameters.iter().all(|parameter| parameter.hooks.is_none())
        && body.statements.iter().all(|statement| {
            let Statement::Expression(ExpressionStatement { expression: Expression::Assignment(assignment), .. }) =
                statement
            else {
                return statement.is_noop();
            };

            matches!(assignment.operator, AssignmentOperator::Assign(_))
                && matches!(
                    assignment.lhs,
                    Expression::Access(Access::Property(PropertyAccess {
                        object: Expression::Variable(Variable::Direct(object)),
                        property: ClassLikeMemberSelector::Identifier(_),
                        ..
                    })) if object.name == b"$this"
                )
                && matches!(
                    assignment.rhs,
                    Expression::Variable(Variable::Direct(_)) | Expression::Literal(_) | Expression::ConstantAccess(_)
                )
        })
}

#[inline]
pub fn scan_method<'arena, A>(
    functionlike_id: (Word, Word),
    method: &'arena Method<'arena>,
    class_like_metadata: &ClassLikeMetadata,
    context: &mut Context<'_, 'arena, A>,
    scope: &NamespaceScope,
    type_resolution_context: Option<TypeResolutionContext>,
) -> Option<FunctionLikeMetadata>
where
    A: Arena,
{
    let span = method.span();

    let mut flags = MetadataFlags::origin_flags(context.file.file_type);

    if method.ampersand.is_some() {
        flags |= MetadataFlags::BY_REFERENCE;
    }

    let verdict = evaluate_version_attributes(&method.attribute_lists, context, context.php_version);

    let lookup_name = ascii_lowercase_word(method.name.value);
    let display_name = word(method.name.value);

    let mut metadata = FunctionLikeMetadata::new(FunctionLikeKind::Method, lookup_name, display_name, span, flags);
    metadata.version_constraint = verdict.constraint;
    metadata.attributes =
        scan_attribute_lists(&method.attribute_lists, context, scope, Some(class_like_metadata.original_name));
    metadata.type_resolution_context = type_resolution_context.filter(|c| !c.is_empty());

    metadata.name_span = Some(method.name.span);
    metadata.parameters = method
        .parameter_list
        .parameters
        .iter()
        .filter_map(|p| scan_function_like_parameter(p, Some(class_like_metadata.original_name), context, scope))
        .collect();

    if let Some(return_hint) = method.return_type_hint.as_ref() {
        metadata.set_return_type_declaration_metadata(Some(get_type_metadata_from_hint(
            &return_hint.hint,
            Some(class_like_metadata.original_name),
            context,
        )));
    } else if method.name.value.eq_ignore_ascii_case(b"__tostring") {
        metadata.set_return_type_declaration_metadata(Some(TypeMetadata::new(get_string(), method.name.span)));
    }

    let method_name_str = method.name.value;

    let mut method_metadata = MethodMetadata {
        is_final: method.modifiers.contains_final(),
        is_abstract: method.modifiers.contains_abstract(),
        is_static: method.modifiers.contains_static(),
        is_constructor: method_name_str.eq_ignore_ascii_case(b"__construct"),
        visibility: if let Some(v) = method.modifiers.get_first_visibility() {
            Visibility::try_from(v).unwrap_or(Visibility::Public)
        } else {
            Visibility::Public
        },
        where_constraints: WordMap::default(),
        this_out_type: None,
    };

    if let MethodBody::Concrete(block) = &method.body {
        if utils::block_has_yield(block) {
            metadata.flags |= MetadataFlags::HAS_YIELD;
        }

        if utils::block_has_throws(block) {
            metadata.flags |= MetadataFlags::HAS_THROW;
        }

        if method_metadata.is_constructor && only_assigns_properties(method, block) {
            metadata.flags |= MetadataFlags::ONLY_ASSIGNS_PROPERTIES;
        }

        collect_globals_into(block, &mut metadata.globals_accessed);
    } else {
        method_metadata.is_abstract = true;
    }

    metadata.method_metadata = Some(method_metadata);

    scan_function_like_docblock(
        span,
        functionlike_id,
        &mut metadata,
        Some(class_like_metadata.original_name),
        context,
        scope,
    );

    if let MethodBody::Concrete(block) = &method.body {
        infer_assertions_from_block_body(block, &mut metadata, context.resolved_names);
    }

    if metadata.attributes.iter().any(|attr| attr.name.as_bytes().eq_ignore_ascii_case(b"Deprecated")) {
        metadata.flags |= MetadataFlags::DEPRECATED;
    }

    // Automatically mark known fiber-suspending methods.
    if method.name.value.eq_ignore_ascii_case(b"suspend")
        && class_like_metadata.name.as_bytes().eq_ignore_ascii_case(b"revolt\\eventloop\\suspension")
    {
        metadata.flags |= MetadataFlags::SUSPENDS_FIBER;
    }

    if class_like_metadata.flags.forbids_named_arguments() {
        metadata.flags |= MetadataFlags::NO_NAMED_ARGUMENTS;
    }

    Some(metadata)
}

#[inline]
pub fn scan_function<'arena, A>(
    functionlike_id: (Word, Word),
    function: &'arena Function<'arena>,
    classname: Option<Word>,
    context: &mut Context<'_, 'arena, A>,
    scope: &NamespaceScope,
    type_resolution_context: TypeResolutionContext,
    constants: Option<&WordMap<ConstantMetadata>>,
) -> Option<FunctionLikeMetadata>
where
    A: Arena,
{
    let verdict = evaluate_version_attributes(&function.attribute_lists, context, context.php_version);

    let mut flags = MetadataFlags::origin_flags(context.file.file_type);

    if utils::block_has_yield(&function.body) {
        flags |= MetadataFlags::HAS_YIELD;
    }

    if utils::block_has_throws(&function.body) {
        flags |= MetadataFlags::HAS_THROW;
    }

    if function.ampersand.is_some() {
        flags |= MetadataFlags::BY_REFERENCE;
    }

    let name = context.resolved_names.get(&function.name);
    let lookup_name = ascii_lowercase_word(name);
    let display_name = word(name);

    let mut metadata =
        FunctionLikeMetadata::new(FunctionLikeKind::Function, lookup_name, display_name, function.span(), flags);
    metadata.version_constraint = verdict.constraint;
    collect_globals_into(&function.body, &mut metadata.globals_accessed);

    metadata.name_span = Some(function.name.span);
    metadata.parameters = function
        .parameter_list
        .parameters
        .iter()
        .filter_map(|p| scan_function_like_parameter_with_constants(p, classname, context, scope, constants))
        .collect();

    metadata.attributes = scan_attribute_lists(&function.attribute_lists, context, scope, classname);
    metadata.type_resolution_context =
        if type_resolution_context.is_empty() { None } else { Some(type_resolution_context) };

    if let Some(return_hint) = function.return_type_hint.as_ref() {
        metadata.set_return_type_declaration_metadata(Some(get_type_metadata_from_hint(
            &return_hint.hint,
            classname,
            context,
        )));
    }

    scan_function_like_docblock(function.span(), functionlike_id, &mut metadata, classname, context, scope);

    infer_assertions_from_block_body(&function.body, &mut metadata, context.resolved_names);

    if metadata.attributes.iter().any(|attr| attr.name.as_bytes().eq_ignore_ascii_case(b"Deprecated")) {
        metadata.flags |= MetadataFlags::DEPRECATED;
    }

    Some(metadata)
}

#[inline]
pub fn scan_closure<'arena, A>(
    functionlike_id: (Word, Word),
    closure: &'arena Closure<'arena>,
    classname: Option<Word>,
    context: &mut Context<'_, 'arena, A>,
    scope: &NamespaceScope,
    type_resolution_context: TypeResolutionContext,
) -> FunctionLikeMetadata
where
    A: Arena,
{
    let span = closure.span();

    let mut flags = MetadataFlags::origin_flags(context.file.file_type);

    if utils::block_has_yield(&closure.body) {
        flags |= MetadataFlags::HAS_YIELD;
    }

    if utils::block_has_throws(&closure.body) {
        flags |= MetadataFlags::HAS_THROW;
    }

    if closure.r#static.is_some() {
        flags |= MetadataFlags::STATIC;
    }

    if closure.ampersand.is_some() {
        flags |= MetadataFlags::BY_REFERENCE;
    }

    let synthetic_name = functionlike_id.1;

    let mut metadata =
        FunctionLikeMetadata::new(FunctionLikeKind::Closure, synthetic_name, synthetic_name, span, flags)
            .with_parameters(
                closure
                    .parameter_list
                    .parameters
                    .iter()
                    .filter_map(|p| scan_function_like_parameter(p, classname, context, scope)),
            );
    collect_globals_into(&closure.body, &mut metadata.globals_accessed);

    metadata.attributes = scan_attribute_lists(&closure.attribute_lists, context, scope, classname);
    metadata.type_resolution_context =
        if type_resolution_context.is_empty() { None } else { Some(type_resolution_context) };

    if let Some(return_hint) = closure.return_type_hint.as_ref() {
        metadata.set_return_type_declaration_metadata(Some(get_type_metadata_from_hint(
            &return_hint.hint,
            classname,
            context,
        )));
    }

    scan_function_like_docblock(span, functionlike_id, &mut metadata, classname, context, scope);

    infer_assertions_from_block_body(&closure.body, &mut metadata, context.resolved_names);

    metadata
}

#[inline]
pub fn scan_arrow_function<'arena, A>(
    functionlike_id: (Word, Word),
    arrow_function: &'arena ArrowFunction<'arena>,
    classname: Option<Word>,
    context: &mut Context<'_, 'arena, A>,
    scope: &NamespaceScope,
    type_resolution_context: TypeResolutionContext,
) -> FunctionLikeMetadata
where
    A: Arena,
{
    let span = arrow_function.span();

    let mut flags = MetadataFlags::origin_flags(context.file.file_type);

    if utils::expression_has_yield(arrow_function.expression) {
        flags |= MetadataFlags::HAS_YIELD;
    }

    if utils::expression_has_throws(arrow_function.expression) {
        flags |= MetadataFlags::HAS_THROW;
    }

    if arrow_function.r#static.is_some() {
        flags |= MetadataFlags::STATIC;
    }

    if arrow_function.ampersand.is_some() {
        flags |= MetadataFlags::BY_REFERENCE;
    }

    let synthetic_name = functionlike_id.1;

    let mut metadata =
        FunctionLikeMetadata::new(FunctionLikeKind::ArrowFunction, synthetic_name, synthetic_name, span, flags)
            .with_parameters(
                arrow_function
                    .parameter_list
                    .parameters
                    .iter()
                    .filter_map(|p| scan_function_like_parameter(p, classname, context, scope)),
            );

    metadata.attributes = scan_attribute_lists(&arrow_function.attribute_lists, context, scope, classname);
    metadata.type_resolution_context =
        if type_resolution_context.is_empty() { None } else { Some(type_resolution_context) };

    if let Some(return_hint) = arrow_function.return_type_hint.as_ref() {
        metadata.set_return_type_declaration_metadata(Some(get_type_metadata_from_hint(
            &return_hint.hint,
            classname,
            context,
        )));
    }

    scan_function_like_docblock(span, functionlike_id, &mut metadata, classname, context, scope);

    infer_assertions_from_expression_body(arrow_function.expression, &mut metadata, context.resolved_names);

    metadata
}

fn scan_function_like_docblock<A>(
    span: Span,
    functionlike_id: (Word, Word),
    metadata: &mut FunctionLikeMetadata,
    classname: Option<Word>,
    context: &Context<'_, '_, A>,
    scope: &NamespaceScope,
) where
    A: Arena,
{
    let docblock = if matches!(metadata.kind, FunctionLikeKind::Closure | FunctionLikeKind::ArrowFunction) {
        context.get_closure_docblock(span)
    } else {
        context.get_docblock(span)
    };

    let Some(document) = docblock.map(|docblock| parse_docblock_trivia(context, docblock)) else {
        metadata.has_docblock = false;
        scan_parameter_docblocks(metadata, classname, context, scope);

        return;
    };

    metadata.has_docblock = true;

    for parse_error in document.errors {
        metadata.issues.push(
            Issue::error("Failed to parse function-like docblock comment.")
                .with_code(ScanningIssueKind::MalformedDocblockComment)
                .with_annotation(Annotation::primary(parse_error.span()).with_message(parse_error.to_string()))
                .with_note(parse_error.note())
                .with_help(parse_error.help()),
        );
    }

    let mut ignore_nullable_return = false;
    let mut ignore_falsable_return = false;

    for element in document.elements.iter() {
        let tag = match element {
            Element::Tag(tag) => tag,
            Element::Text(text) => {
                let has_inline_inherit_doc = text.segments.iter().any(|segment| {
                    matches!(
                        segment,
                        TextSegment::InlineTag(inline_tag)
                            if matches!(inline_tag.tag.value, TagValue::InheritDoc(_))
                    )
                });

                if has_inline_inherit_doc {
                    metadata.flags |= MetadataFlags::INHERITS_DOCS;
                }

                continue;
            }
            Element::Code(_) => continue,
        };

        if apply_function_like_metadata_flag(&mut metadata.flags, &mut metadata.explicit_docblock_flags, &tag.value) {
            continue;
        }

        match &tag.value {
            TagValue::IgnoreNullableReturn(_) => {
                metadata.flags |= MetadataFlags::IGNORE_NULLABLE_RETURN;
                ignore_nullable_return = true;
            }
            TagValue::IgnoreFalsableReturn(_) => {
                metadata.flags |= MetadataFlags::IGNORE_FALSABLE_RETURN;
                ignore_falsable_return = true;
            }
            TagValue::InheritDoc(_) => {
                metadata.flags |= MetadataFlags::INHERITS_DOCS;
            }
            _ => {}
        }
    }

    let mut type_context = metadata.type_resolution_context.take().unwrap_or_default();
    for resolve_bounds in [false, true] {
        for tag in document.tags() {
            let TagValue::Template(template) = &tag.value else {
                continue;
            };

            let template_name = word(template.name.value);
            let placeholder = if bound_names_itself(template) {
                type_context.get_template_definitions_mut().remove(&template_name)
            } else {
                type_context.get_template_definitions_mut().get(&template_name).cloned()
            };
            let bound = match &template.bound {
                Some(bound) if resolve_bounds => {
                    builder::get_union_from_type(bound.r#type, scope, &type_context, classname).ok()
                }
                _ => None,
            };

            type_context = match bound {
                Some(bound) => type_context.with_template_definition(
                    template_name,
                    vec![GenericTemplate::new(GenericParent::FunctionLike(functionlike_id), bound)],
                ),
                None => type_context.with_template_definition(
                    template_name,
                    placeholder.unwrap_or_else(|| {
                        vec![GenericTemplate::new(GenericParent::FunctionLike(functionlike_id), get_mixed())]
                    }),
                ),
            };
        }
    }

    for tag in document.tags() {
        let TagValue::TypeAliasImport(import) = &tag.value else {
            continue;
        };

        let source_class = ascii_lowercase_word(&scope.resolve_str(NameKind::Default, import.imported_from.value).0);
        let type_name = word(import.imported_alias.value);
        let alias = import.imported_as.as_ref().map_or(type_name, |renamed| word(renamed.local.value));

        type_context = type_context.with_imported_type_alias(alias, source_class, type_name);
    }

    for reports_errors in [false, true] {
        for tag in document.tags() {
            let TagValue::TypeAlias(type_alias) = &tag.value else {
                continue;
            };

            match scan_type_alias(type_alias, functionlike_id.1, classname, &type_context, scope) {
                Ok((templates, type_metadata)) => {
                    type_context = type_context.with_local_type_alias(
                        word(type_alias.alias.value),
                        templates,
                        type_metadata.type_union,
                    );
                }
                Err(typing_error) if reports_errors => metadata.issues.push(typing_error_issue(
                    "Could not resolve the type in the `@type` tag.",
                    ScanningIssueKind::InvalidTypeTag,
                    &typing_error,
                )),
                Err(_) => {}
            }
        }
    }

    for tag in document.tags() {
        let TagValue::Template(template) = &tag.value else {
            continue;
        };

        let template_name = word(template.name.value);
        if bound_names_itself(template) {
            type_context.get_template_definitions_mut().remove(&template_name);
        }
        let template_as_type = if let Some(bound) = &template.bound {
            match builder::get_union_from_type(bound.r#type, scope, &type_context, classname) {
                Ok(tunion) => tunion,
                Err(typing_error) => {
                    metadata.issues.push(typing_error_issue(
                        "Invalid `@template` type.",
                        ScanningIssueKind::InvalidTemplateTag,
                        &typing_error,
                    ));

                    continue;
                }
            }
        } else {
            get_mixed()
        };

        let template_default = if let Some(default) = &template.default {
            match builder::get_union_from_type(default.r#type, scope, &type_context, classname) {
                Ok(tunion) => Some(tunion),
                Err(typing_error) => {
                    metadata.issues.push(typing_error_issue(
                        "Invalid `@template` default type.",
                        ScanningIssueKind::InvalidTemplateTag,
                        &typing_error,
                    ));

                    None
                }
            }
        } else {
            None
        };

        let definition = GenericTemplate::new(GenericParent::FunctionLike(functionlike_id), template_as_type)
            .with_default(template_default);

        metadata.add_template_type(template_name, definition.clone());
        type_context = type_context.with_template_definition(template_name, vec![definition]);
    }

    // Names of the declared parameters, used to tell Psalm-style parameter links
    // (`@param $prototype $value`, `@return $value`) apart from typos (`@return $mixed`).
    let parameter_names: Vec<Word> = metadata.parameters.iter().map(|parameter| parameter.get_name().0).collect();

    for_each_tag_by_ascending_trust(&document, |tag| {
        let TagValue::Param(parameter_tag) = &tag.value else {
            return;
        };

        let Some(parameter_variable) = parameter_tag.parameter else {
            return;
        };

        let parameter_name = word(parameter_variable.value);
        let is_variadic = parameter_tag.is_variadic();

        let Some(parameter_metadata) = metadata.get_parameter_mut(parameter_name) else {
            metadata.issues.push(
                Issue::error("The @param tag references an unknown parameter.")
                    .with_code(ScanningIssueKind::InvalidParamTag)
                    .with_annotation(
                        Annotation::primary(parameter_tag.span())
                            .with_message(format!("Parameter `{parameter_variable}` is not defined in this function")),
                    )
                    .with_note(
                        "Each `@param` tag in a docblock must correspond to a parameter in the function's signature.",
                    )
                    .with_help("Please check for typos or add the parameter to the function signature."),
            );

            return;
        };

        let mut variadic_mismatch_issue = None;
        if is_variadic && !parameter_metadata.flags.is_variadic() {
            let parameter_span = parameter_metadata.get_span();
            parameter_metadata.flags |= MetadataFlags::VARIADIC;

            variadic_mismatch_issue = Some(
                Issue::error("@param tag has a variadic mismatch.")
                    .with_code(ScanningIssueKind::InvalidParamTag)
                    .with_annotation(Annotation::primary(parameter_tag.span()).with_message(
                        "This docblock declares the parameter as variadic, but the function signature does not",
                    ))
                    .with_annotation(
                        Annotation::secondary(parameter_span)
                            .with_message("The parameter is declared here without being variadic"),
                    )
                    .with_note("The use of `...` in the `@param` tag must match the function's parameter declaration.")
                    .with_help("Either add `...` to the parameter in the function signature or remove it from the `@param` tag."),
            );
        }

        match reject_unresolvable_tag_variable(parameter_tag.r#type, |name| parameter_names.contains(&word(name)))
            .and_then(|()| get_type_metadata_from_type(parameter_tag.r#type, classname, &type_context, scope))
        {
            Ok(mut provided_type) => {
                let resulting_type = if !is_variadic
                    && parameter_metadata.flags.is_variadic()
                    && let Some(array_value) = provided_type.type_union.get_single_value_of_array_like()
                {
                    provided_type.type_union = array_value.into_owned();
                    provided_type
                } else {
                    provided_type
                };

                let real_type = parameter_metadata.type_metadata.as_ref();
                let resulting_type = merge_type_preserving_nullability(resulting_type, real_type);

                parameter_metadata.set_type_metadata(Some(resulting_type));
            }
            Err(typing_error) => {
                metadata.issues.push(typing_error_issue(
                    "Could not resolve the type for the @param tag.",
                    ScanningIssueKind::InvalidParamTag,
                    &typing_error,
                ));
            }
        }

        if let Some(variadic_mismatch_issue) = variadic_mismatch_issue {
            metadata.issues.push(variadic_mismatch_issue);
        }
    });

    for parameter_metadata in metadata.get_parameters_mut() {
        parameter_metadata.add_null_from_null_default();
    }

    for tag in document.tags() {
        let TagValue::ParamOut(param_out) = &tag.value else {
            continue;
        };

        let param_name = word(param_out.parameter.value);

        let Some(parameter_metadata) = metadata.get_parameter_mut(param_name) else {
            metadata.issues.push(
                Issue::error("@param-out tag references an unknown parameter.")
                    .with_code(ScanningIssueKind::InvalidParamOutTag)
                    .with_annotation(
                        Annotation::primary(param_out.span())
                            .with_message(format!("Parameter `{}` does not exist", param_out.parameter)),
                    )
                    .with_note("The `@param-out` tag specifies the type of a by-reference parameter after the function has executed.")
                    .with_help("Check for typos or ensure this parameter exists in the function signature."),
            );

            continue;
        };

        if !parameter_metadata.flags.is_by_reference() {
            metadata.issues.push(
                Issue::error("@param-out tag used on a non-by-reference parameter")
                    .with_code(ScanningIssueKind::InvalidParamOutTag)
                    .with_annotation(
                        Annotation::primary(param_out.span())
                            .with_message("This parameter is not declared as by-reference"),
                    )
                    .with_note("The `@param-out` tag can only be used with parameters that are passed by reference.")
                    .with_help("Ensure the parameter is declared with `&` in the function signature."),
            );

            continue;
        }

        match get_type_metadata_from_type(param_out.r#type, classname, &type_context, scope) {
            Ok(parameter_out_type) => {
                parameter_metadata.out_type = Some(parameter_out_type);
            }
            Err(typing_error) => {
                metadata.issues.push(typing_error_issue(
                    "Invalid `@param-out` type string.",
                    ScanningIssueKind::InvalidParamOutTag,
                    &typing_error,
                ));
            }
        }
    }

    for tag in document.tags() {
        let TagValue::ParamClosureThis(param_closure_this) = &tag.value else {
            continue;
        };

        let param_name = word(param_closure_this.parameter.value);

        let Some(parameter_metadata) = metadata.get_parameter_mut(param_name) else {
            metadata.issues.push(
                Issue::error("@param-closure-this tag references an unknown parameter.")
                    .with_code(ScanningIssueKind::InvalidParamClosureThisTag)
                    .with_annotation(
                        Annotation::primary(param_closure_this.span())
                            .with_message(format!("Parameter `{}` does not exist", param_closure_this.parameter)),
                    )
                    .with_note("The `@param-closure-this` tag specifies the type of `$this` bound inside a closure passed as this parameter.")
                    .with_help("Check for typos or ensure this parameter exists in the function signature."),
            );

            continue;
        };

        match get_type_metadata_from_type(param_closure_this.r#type, classname, &type_context, scope) {
            Ok(closure_this_type) => {
                parameter_metadata.closure_this_type = Some(closure_this_type);
            }
            Err(typing_error) => {
                metadata.issues.push(typing_error_issue(
                    "Invalid `@param-closure-this` type string.",
                    ScanningIssueKind::InvalidParamClosureThisTag,
                    &typing_error,
                ));
            }
        }
    }

    let return_tag = find_most_trusted_tag(&document, |tag| match &tag.value {
        TagValue::Return(return_tag) => Some(*return_tag),
        _ => None,
    });

    if let Some(return_type) = return_tag.as_ref() {
        match reject_unresolvable_tag_variable(return_type.r#type, |name| parameter_names.contains(&word(name)))
            .and_then(|()| get_type_metadata_from_type(return_type.r#type, classname, &type_context, scope))
        {
            Ok(return_type_signature) => {
                let is_abstract_method = metadata.method_metadata.as_ref().is_some_and(|m| m.is_abstract);
                let return_type_signature = if is_abstract_method {
                    return_type_signature
                } else {
                    let real_type = metadata.return_type_declaration_metadata.as_ref();
                    if matches!(context.file.file_type, FileType::Host | FileType::Vendored)
                        && !lies_outside_native(&return_type_signature, real_type)
                    {
                        merge_return_type_with_native(return_type_signature, real_type)
                    } else {
                        merge_type_preserving_nullability(return_type_signature, real_type)
                    }
                };
                metadata.set_return_type_metadata(Some(return_type_signature));
            }
            Err(typing_error) => {
                metadata.issues.push(typing_error_issue(
                    "Failed to resolve `@return` type string.",
                    ScanningIssueKind::InvalidReturnTag,
                    &typing_error,
                ));
            }
        }
    }

    for tag in document.tags() {
        let TagValue::Where(where_tag) = &tag.value else {
            continue;
        };

        let Some(method_metadata) = metadata.get_method_metadata_mut() else {
            metadata.issues.push(
                Issue::error("`@where` tag cannot be used on functions or closures.")
                    .with_code(ScanningIssueKind::InvalidWhereTag)
                    .with_annotation(
                        Annotation::primary(where_tag.span())
                            .with_message("`@where` is only valid on instance methods"),
                    )
                    .with_note("The `@where` tag constrains template types based on the instance type of `$this`. Functions and closures do not have a `$this` context.")
                    .with_help("Remove the `@where` tag. If you need this logic, consider refactoring it into an instance method on a class."),
            );

            continue;
        };

        if method_metadata.is_static {
            metadata.issues.push(
                Issue::error("`@where` tag cannot be used on static methods.")
                    .with_code(ScanningIssueKind::InvalidWhereTag)
                    .with_annotation(
                        Annotation::primary(where_tag.span())
                            .with_message("This constraint is not allowed on a static method"),
                    )
                    .with_note("The `@where` tag constrains template types based on the instance type of `$this`. Static methods are not tied to an instance and have no `$this` context.")
                    .with_help("Remove the `@where` tag. To constrain a template type on a static method, use a type bound like `@template T of SomeInterface` instead."),
            );

            continue;
        }

        match get_type_metadata_from_type(where_tag.r#type, classname, &type_context, scope) {
            Ok(constraint_type) => {
                let template_name = word(where_tag.name.value);

                method_metadata.where_constraints.insert(template_name, constraint_type);
            }
            Err(typing_error) => metadata.issues.push(
                Issue::error(format!("Invalid constraint type `{}` in `@where` tag.", where_tag.r#type))
                    .with_code(ScanningIssueKind::InvalidWhereTag)
                    .with_annotation(Annotation::primary(typing_error.span()).with_message(typing_error.to_string()))
                    .with_note(typing_error.note())
                    .with_help(typing_error.help()),
            ),
        }
    }

    if let Some(method_metadata) = metadata.method_metadata.as_mut()
        && let Some(this_out) = find_most_trusted_tag(&document, |tag| match &tag.value {
            TagValue::SelfOut(this_out) => Some(*this_out),
            _ => None,
        })
    {
        match get_type_metadata_from_type(this_out.r#type, classname, &type_context, scope) {
            Ok(this_out_type) => method_metadata.this_out_type = Some(this_out_type),
            Err(typing_error) => metadata.issues.push(typing_error_issue(
                "Invalid `@this-out` type string.",
                ScanningIssueKind::InvalidThisOutTag,
                &typing_error,
            )),
        }
    }

    for tag in document.tags() {
        let TagValue::Throws(thrown) = &tag.value else {
            continue;
        };

        match get_type_metadata_from_type(thrown.r#type, classname, &type_context, scope) {
            Ok(thrown_type) => {
                metadata.thrown_types.push(thrown_type);
            }
            Err(typing_error) => {
                metadata.issues.push(typing_error_issue(
                    "Invalid `@throws` type string.",
                    ScanningIssueKind::InvalidThrowsTag,
                    &typing_error,
                ));
            }
        }
    }

    for tag in document.tags() {
        let (TagValue::Assert(assertion_tag)
        | TagValue::AssertIfTrue(assertion_tag)
        | TagValue::AssertIfFalse(assertion_tag)) = &tag.value
        else {
            continue;
        };

        if assertion_tag
            .description
            .is_some_and(|description| description.span.start.offset == assertion_tag.subject.span().end.offset)
        {
            continue;
        }

        let mut subject_root = &assertion_tag.subject;
        while let AssertSubject::Method { object, .. } | AssertSubject::Property { object, .. } = subject_root {
            subject_root = object;
        }

        if let AssertSubject::Parameter { variable } = subject_root
            && (variable.value != b"$this" || matches!(metadata.kind, FunctionLikeKind::Function))
            && metadata.get_parameter(word(variable.value)).is_none()
        {
            metadata.issues.push(
                Issue::error("The assertion names an unknown parameter.")
                    .with_code(ScanningIssueKind::InvalidAssertionTag)
                    .with_annotation(
                        Annotation::primary(assertion_tag.span())
                            .with_message(format!("Parameter `{variable}` does not exist")),
                    )
                    .with_note("An assertion can only describe a parameter, a property or method of one, or `$this` in a method.")
                    .with_help("Check for typos or ensure this parameter exists in the function signature."),
            );

            continue;
        }

        let assertion_subject = assertion_subject_word(&assertion_tag.subject);
        let conditional = matches!(tag.value, TagValue::AssertIfTrue(_) | TagValue::AssertIfFalse(_));
        let assertions =
            parse_assertions_from_tag(assertion_tag, conditional, classname, &type_context, scope, metadata);

        let bucket = match &tag.value {
            TagValue::AssertIfTrue(_) => &mut metadata.if_true_assertions,
            TagValue::AssertIfFalse(_) => &mut metadata.if_false_assertions,
            _ => &mut metadata.assertions,
        };

        add_tag_assertions(bucket.entry(assertion_subject).or_default(), assertions);
    }

    metadata.type_resolution_context = Some(type_context);
    scan_parameter_docblocks(metadata, classname, context, scope);

    if ignore_nullable_return || ignore_falsable_return {
        if let Some(return_type) = &mut metadata.return_type_metadata {
            return_type.type_union.set_ignore_nullable_issues(ignore_nullable_return);
            return_type.type_union.set_ignore_falsable_issues(ignore_falsable_return);
        }

        if let Some(return_type) = &mut metadata.return_type_declaration_metadata {
            return_type.type_union.set_ignore_nullable_issues(ignore_nullable_return);
            return_type.type_union.set_ignore_falsable_issues(ignore_falsable_return);
        }
    }
}

fn scan_parameter_docblocks<A>(
    metadata: &mut FunctionLikeMetadata,
    classname: Option<Word>,
    context: &Context<'_, '_, A>,
    scope: &NamespaceScope,
) where
    A: Arena,
{
    let default_type_context = TypeResolutionContext::default();
    let type_context = metadata.type_resolution_context.as_ref().unwrap_or(&default_type_context);

    for parameter_metadata in &mut metadata.parameters {
        if parameter_metadata.flags.is_promoted_property()
            || parameter_metadata.type_metadata.as_ref().is_some_and(|type_metadata| type_metadata.from_docblock)
        {
            continue;
        }

        let Some(document) = parse_docblock(context, parameter_metadata.get_span()) else {
            continue;
        };

        for parse_error in document.errors {
            metadata.issues.push(
                Issue::error("Failed to parse parameter docblock comment.")
                    .with_code(ScanningIssueKind::MalformedDocblockComment)
                    .with_annotation(Annotation::primary(parse_error.span()).with_message(parse_error.to_string()))
                    .with_note(parse_error.note())
                    .with_help(parse_error.help()),
            );
        }

        let parameter_name = parameter_metadata.get_name().0;
        let Some(var_type) = find_most_trusted_tag(&document, |tag| match &tag.value {
            TagValue::Var(var)
                if var.path.is_empty()
                    && var.variable.as_ref().is_none_or(|variable| variable.value == parameter_name.as_bytes()) =>
            {
                Some(var.r#type)
            }
            _ => None,
        }) else {
            continue;
        };

        match reject_unresolvable_tag_variable(var_type, |_| false)
            .and_then(|()| get_type_metadata_from_type(var_type, classname, type_context, scope))
        {
            Ok(provided_type) => {
                let real_type = parameter_metadata.type_metadata.as_ref();
                let resulting_type = merge_type_preserving_nullability(provided_type, real_type);

                parameter_metadata.set_type_metadata(Some(resulting_type));
                parameter_metadata.add_null_from_null_default();
            }
            Err(typing_error) => {
                metadata.issues.push(typing_error_issue(
                    "Could not resolve the type for the @var tag.",
                    ScanningIssueKind::InvalidVarTag,
                    &typing_error,
                ));
            }
        }
    }
}

fn parse_assertions_from_tag(
    assertion_tag: &AssertTagValue<'_>,
    conditional: bool,
    classname: Option<Word>,
    type_context: &TypeResolutionContext,
    scope: &NamespaceScope,
    function_like_metadata: &mut FunctionLikeMetadata,
) -> Vec<Assertion> {
    let mut assertions = Vec::new();

    let is_negation = assertion_tag.is_negated();
    // `=` only keeps a conditional assertion from narrowing the other branch; a plain assertion has none.
    let is_equal = conditional && assertion_tag.is_equality();

    let asserted_type = match &assertion_tag.pattern {
        AssertPattern::Truthy(_) => {
            assertions.push(if is_negation { Assertion::Falsy } else { Assertion::Truthy });

            return assertions;
        }
        AssertPattern::Falsy(_) => {
            assertions.push(if is_negation { Assertion::Truthy } else { Assertion::Falsy });

            return assertions;
        }
        AssertPattern::NonEmpty(_) => {
            assertions.push(if is_negation { Assertion::Empty } else { Assertion::NonEmpty });

            return assertions;
        }
        AssertPattern::Type(asserted_type) => asserted_type,
    };

    if !is_equal && matches!(asserted_type, Type::Empty(_)) {
        assertions.push(if is_negation { Assertion::NonEmpty } else { Assertion::Empty });

        return assertions;
    }

    match get_type_metadata_from_type(asserted_type, classname, type_context, scope) {
        Ok(type_metadata) => match (is_equal, is_negation) {
            (true, true) => {
                for atomic in type_metadata.type_union.types.into_owned() {
                    assertions.push(Assertion::IsNotIdentical(atomic));
                }
            }
            (true, false) => {
                for atomic in type_metadata.type_union.types.into_owned() {
                    assertions.push(Assertion::IsIdentical(atomic));
                }
            }
            (false, true) => {
                for atomic in type_metadata.type_union.types.into_owned() {
                    match truthiness_keyword(&atomic) {
                        Some(keyword_types) => assertions.extend(keyword_types.into_iter().map(Assertion::IsNotType)),
                        None => assertions.push(Assertion::IsNotType(atomic)),
                    }
                }
            }
            (false, false) => {
                for atomic in type_metadata.type_union.types.into_owned() {
                    match truthiness_keyword(&atomic) {
                        Some(keyword_types) => assertions.extend(keyword_types.into_iter().map(Assertion::IsType)),
                        None => assertions.push(Assertion::IsType(atomic)),
                    }
                }
            }
        },
        Err(typing_error) => {
            function_like_metadata.issues.push(typing_error_issue(
                "Failed to resolve assertion type string.",
                ScanningIssueKind::InvalidAssertionTag,
                &typing_error,
            ));
        }
    }

    assertions
}

/// Every tag of a subject holds, while the types inside one tag are alternatives, so types from two tags intersect.
fn add_tag_assertions(existing: &mut Vec<Assertion>, mut assertions: Vec<Assertion>) {
    let asserts_type = |assertion: &Assertion| matches!(assertion, Assertion::IsType(_) | Assertion::IsIdentical(_));
    let asserted_types = |assertions: &[Assertion]| -> Vec<TAtomic> {
        assertions.iter().filter(|a| asserts_type(a)).filter_map(Assertion::get_type).cloned().collect()
    };

    let existing_types = asserted_types(existing);
    let types = asserted_types(&assertions);
    if existing_types.is_empty() || types.is_empty() {
        existing.extend(assertions);
        return;
    }

    let is_equality = existing.iter().chain(&assertions).any(|a| matches!(a, Assertion::IsIdentical(_)));
    existing.retain(|assertion| !asserts_type(assertion));
    assertions.retain(|assertion| !asserts_type(assertion));
    existing.append(&mut assertions);

    let types = if existing_types == types {
        types
    } else {
        let mut intersection = TDerivedIntersection::new(TUnion::from_vec(existing_types));
        intersection.add_intersection_type(TAtomic::Derived(TDerived::Intersection(TDerivedIntersection::new(
            TUnion::from_vec(types),
        ))));

        vec![TAtomic::Derived(TDerived::Intersection(intersection))]
    };

    existing.extend(types.into_iter().map(if is_equality { Assertion::IsIdentical } else { Assertion::IsType }));
}

/// `truthy` and `falsy` inside an asserted union are the truthiness keywords, not class names.
fn truthiness_keyword(atomic: &TAtomic) -> Option<Vec<TAtomic>> {
    let TAtomic::Reference(TReference::Symbol { name, parameters: None, intersection_types: None, .. }) = atomic else {
        return None;
    };

    let bytes = name.as_bytes();
    let short_name = bytes.rsplit(|byte| *byte == b'\\').next().unwrap_or(bytes);
    if short_name.eq_ignore_ascii_case(b"truthy") {
        Some(vec![TAtomic::Mixed(TMixed::truthy())])
    } else if short_name.eq_ignore_ascii_case(b"falsy") {
        Some(get_empty().types.into_owned())
    } else {
        None
    }
}

/// Collects every variable imported via `global $x;` anywhere in `block`, without
/// descending into nested function/closure/arrow-function definitions (those are
/// separate scopes).
pub fn collect_globals_into(block: &Block, globals: &mut WordSet) {
    for statement in &block.statements {
        collect_globals_from_statement(statement, globals);
    }
}

fn collect_globals_from_statement(statement: &Statement, globals: &mut WordSet) {
    match statement {
        Statement::Global(global) => {
            for variable in &global.variables {
                if let Variable::Direct(direct) = variable {
                    globals.insert(word(direct.name));
                }
            }
        }
        Statement::Block(block) => collect_globals_into(block, globals),
        Statement::Namespace(namespace) => {
            for statement in namespace.statements() {
                collect_globals_from_statement(statement, globals);
            }
        }
        Statement::If(r#if) => match &r#if.body {
            IfBody::Statement(body) => {
                collect_globals_from_statement(body.statement, globals);
                for else_if in &body.else_if_clauses {
                    collect_globals_from_statement(else_if.statement, globals);
                }
                if let Some(else_clause) = &body.else_clause {
                    collect_globals_from_statement(else_clause.statement, globals);
                }
            }
            IfBody::ColonDelimited(body) => {
                for statement in &body.statements {
                    collect_globals_from_statement(statement, globals);
                }
                for else_if in &body.else_if_clauses {
                    for statement in &else_if.statements {
                        collect_globals_from_statement(statement, globals);
                    }
                }
                if let Some(else_clause) = &body.else_clause {
                    for statement in &else_clause.statements {
                        collect_globals_from_statement(statement, globals);
                    }
                }
            }
        },
        Statement::For(r#for) => match &r#for.body {
            ForBody::Statement(statement) => collect_globals_from_statement(statement, globals),
            ForBody::ColonDelimited(body) => {
                for statement in &body.statements {
                    collect_globals_from_statement(statement, globals);
                }
            }
        },
        Statement::Foreach(foreach) => match &foreach.body {
            ForeachBody::Statement(statement) => collect_globals_from_statement(statement, globals),
            ForeachBody::ColonDelimited(body) => {
                for statement in &body.statements {
                    collect_globals_from_statement(statement, globals);
                }
            }
        },
        Statement::While(r#while) => match &r#while.body {
            WhileBody::Statement(statement) => collect_globals_from_statement(statement, globals),
            WhileBody::ColonDelimited(body) => {
                for statement in &body.statements {
                    collect_globals_from_statement(statement, globals);
                }
            }
        },
        Statement::DoWhile(do_while) => collect_globals_from_statement(do_while.statement, globals),
        Statement::Switch(switch) => {
            let cases = match &switch.body {
                SwitchBody::BraceDelimited(body) => &body.cases,
                SwitchBody::ColonDelimited(body) => &body.cases,
            };
            for case in cases {
                match case {
                    SwitchCase::Expression(case) => {
                        for statement in &case.statements {
                            collect_globals_from_statement(statement, globals);
                        }
                    }
                    SwitchCase::Default(case) => {
                        for statement in &case.statements {
                            collect_globals_from_statement(statement, globals);
                        }
                    }
                }
            }
        }
        Statement::Try(r#try) => {
            for statement in &r#try.block.statements {
                collect_globals_from_statement(statement, globals);
            }
            for catch in &r#try.catch_clauses {
                for statement in &catch.block.statements {
                    collect_globals_from_statement(statement, globals);
                }
            }
            if let Some(finally) = &r#try.finally_clause {
                for statement in &finally.block.statements {
                    collect_globals_from_statement(statement, globals);
                }
            }
        }
        Statement::Expression(statement) => {
            if let Expression::Assignment(assignment) = statement.expression
                && let Expression::ArrayAccess(access) = assignment.lhs
                && let Expression::Variable(Variable::Direct(base)) = access.array
                && base.name == b"$GLOBALS"
                && let Expression::Literal(Literal::String(key)) = access.index
                && let Some(name) = key.value
            {
                globals.insert(concat_word!(b"$", name));
            }
        }
        _ => {}
    }
}
