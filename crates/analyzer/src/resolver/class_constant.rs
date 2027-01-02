use mago_allocator::Arena;
use mago_word::Word;
use mago_word::concat_word;

use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::class_like_constant::ClassLikeConstantMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::r#enum::TEnum;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::get_class_string;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::ClassLikeConstantSelector;
use mago_syntax::cst::Expression;

use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::editor::MemberKind;
use crate::artifacts::editor::MemberReference;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::resolver::class_name::ResolutionOrigin;
use crate::resolver::class_name::ResolvedClassname;
use crate::resolver::class_name::report_deprecated_class_reference;
use crate::resolver::class_name::resolve_classnames_from_expression;
use crate::resolver::selector::ResolvedSelector;
use crate::resolver::selector::resolve_constant_selector;
use crate::utils::names::display_class_like_name;
use crate::visibility::check_class_constant_visibility;

/// Represents a successfully resolved class constant or enum case.
#[derive(Debug)]
pub struct ResolvedConstant {
    /// The type of the constant's value or the enum case itself.
    pub const_type: TUnion,
    pub declaration: Option<(MemberKind, Span)>,
}

/// Holds the results of a constant resolution attempt.
#[derive(Debug, Default)]
pub struct ConstantResolutionResult {
    /// A list of successfully resolved constants and their types.
    pub constants: Vec<ResolvedConstant>,
    /// Flag indicating if any part of the resolution was ambiguous or dynamic.
    pub has_ambiguous_path: bool,
    /// Flag indicating if any part of the resolution was definitively invalid.
    pub has_invalid_path: bool,
}

/// Resolves all possible class constants from a class expression and a constant selector.
pub fn resolve_class_constants<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    class_expr: &'ast Expression<'arena>,
    constant_selector: &'ast ClassLikeConstantSelector<'arena>,
    class_expr_is_analyzed: bool,
) -> Result<ConstantResolutionResult, AnalysisError>
where
    A: Arena,
{
    let mut result = ConstantResolutionResult::default();
    let mut references = artifacts.editor.as_ref().map(|_| Vec::new());

    // 1. Resolve all possible class names from the expression.
    let classnames =
        resolve_classnames_from_expression(context, block_context, artifacts, class_expr, class_expr_is_analyzed)?;
    let is_class_name = matches!(constant_selector, ClassLikeConstantSelector::Identifier(identifier) if identifier.value.eq_ignore_ascii_case(b"class"));
    if !is_class_name {
        report_deprecated_class_reference(context, block_context, class_expr);
    }

    // 2. Resolve all possible constant names from the selector.
    let selectors = resolve_constant_selector(context, block_context, artifacts, constant_selector)?;

    // 3. Iterate through each combination of class and constant to find valid constants.
    'resolved_classes: for class_resolution in &classnames {
        if class_resolution.is_possibly_invalid() && !(is_class_name && class_resolution.is_from_mixed()) {
            result.has_ambiguous_path = true;
            if class_resolution.origin == ResolutionOrigin::Invalid {
                result.has_invalid_path = true;
            }

            continue;
        }

        for selector_resolution in &selectors {
            // Handle `::class` magic constant
            if let ResolvedSelector::Identifier(const_name) = selector_resolution
                && const_name.as_bytes().eq_ignore_ascii_case(b"class")
            {
                if let Some(const_type) = handle_class_magic_constant(
                    context,
                    block_context,
                    artifacts,
                    class_resolution,
                    class_expr,
                    constant_selector,
                ) {
                    result.constants.push(ResolvedConstant { const_type, declaration: None });
                } else {
                    result.has_invalid_path = true;
                }

                continue;
            }

            let Some(fq_class_id) = class_resolution.fqcn else {
                result.has_ambiguous_path = true;
                report_ambiguous_constant_access(context, class_expr);
                continue 'resolved_classes;
            };

            if selector_resolution.is_dynamic() {
                result.has_ambiguous_path = true;
                continue;
            }

            let Some(const_name) = selector_resolution.name() else {
                result.has_invalid_path = true;
                continue;
            };

            let fq_class_id = std::iter::once(fq_class_id)
                .chain(class_resolution.intersections.iter().filter_map(|intersection| intersection.fqcn))
                .find(|class_id| {
                    context.codebase.get_class_like(class_id.as_bytes()).is_some_and(|metadata| {
                        metadata.constants.contains_key(&const_name) || metadata.enum_cases.contains_key(&const_name)
                    })
                })
                .unwrap_or(fq_class_id);

            // Handle regular constants and enum cases
            let Some(metadata) = context.codebase.get_class_like(fq_class_id.as_bytes()) else {
                if class_resolution.is_parent()
                    && block_context.scope.get_class_like().is_some_and(ClassLikeMetadata::has_incomplete_hierarchy)
                {
                    result.has_ambiguous_path = true;
                    continue;
                }

                result.has_invalid_path = true;
                report_non_existent_class(context, fq_class_id, class_expr.span());
                continue;
            };

            artifacts.symbol_references.add_reference_to_class_member(
                &block_context.scope,
                (metadata.name, const_name),
                false,
            );

            if let Some(resolved_const) = find_constant_in_class(
                context,
                block_context,
                metadata,
                const_name,
                class_expr.span(),
                constant_selector.span(),
                &class_resolution.origin,
            ) {
                if let Some(references) = &mut references {
                    let mut reference = MemberReference::property(
                        block_context.scope.get_reference_origin(),
                        class_expr.span(),
                        constant_selector.span(),
                        const_name,
                    );

                    reference.kind = resolved_const.declaration.map_or(MemberKind::ClassConstant, |(kind, _)| kind);
                    reference.declaration = resolved_const.declaration.map(|(_, span)| span);
                    reference.lookup_class = Some(fq_class_id);
                    reference.static_access = true;
                    reference.dynamic = !matches!(constant_selector, ClassLikeConstantSelector::Identifier(_));
                    reference.uncertain = reference.declaration.is_none();
                    references.push(reference);
                }
                result.constants.push(resolved_const);
            } else {
                result.has_invalid_path = true;
            }
        }
    }

    if let Some(editor) = &mut artifacts.editor {
        editor.members.extend(references.into_iter().flatten().map(|mut reference| {
            reference.uncertain |= result.has_ambiguous_path || result.has_invalid_path;
            reference
        }));
    }

    Ok(result)
}

/// Specific handler for the `::class` magic constant.
fn handle_class_magic_constant<'ast, 'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    block_context: &BlockContext<'_>,
    artifacts: &AnalysisArtifacts,
    class_resolution: &ResolvedClassname,
    class_expr: &'ast Expression<'arena>,
    selector: &'ast ClassLikeConstantSelector<'arena>,
) -> Option<TUnion>
where
    A: Arena,
{
    if matches!(class_resolution.origin, ResolutionOrigin::AnyString) {
        context.collector.report_with_code(
            IssueCode::InvalidClassConstantOnString,
            Issue::error("Cannot use `::class` on an expression of type string.")
                .with_annotation(
                    Annotation::primary(class_expr.span()).with_message("This expression is a string here"),
                )
                .with_annotation(Annotation::secondary(selector.span()).with_message("`::class` used here"))
                .with_note("The `::class` magic constant requires a direct class name or an object instance."),
        );

        return None;
    }

    let generic_class_string = if class_resolution.is_object_instance()
        || class_resolution.is_from_any_object()
        || class_resolution.is_from_mixed()
    {
        artifacts.get_expression_type(class_expr).and_then(|expression_type| {
            if !expression_type.is_single() {
                return None;
            }

            let TAtomic::GenericParameter(TGenericParameter { parameter_name, defining_entity, constraint, .. }) =
                expression_type.get_single()
            else {
                return None;
            };

            Some(TUnion::from_vec(
                constraint
                    .types
                    .iter()
                    .map(|constraint| {
                        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::generic(
                            TClassLikeStringKind::Class,
                            *parameter_name,
                            *defining_entity,
                            constraint.clone(),
                        )))
                    })
                    .collect(),
            ))
        })
    } else {
        None
    };

    let class_string = match class_resolution.fqcn {
        Some(fq_class_id) => {
            if matches!(class_resolution.origin, ResolutionOrigin::Named { is_self: false, is_parent: false })
                && context.codebase.get_class_like(fq_class_id.as_bytes()).is_none()
            {
                report_non_existent_class(context, fq_class_id, class_expr.span());
            }

            if let Some(generic_class_string) = generic_class_string {
                return Some(generic_class_string);
            }

            let is_of_using_class =
                matches!(
                    class_resolution.origin,
                    ResolutionOrigin::Named { is_self: true, .. } | ResolutionOrigin::Named { is_parent: true, .. }
                ) && block_context.scope.get_class_like().is_some_and(|class| class.kind.is_trait());

            if class_resolution.is_object_instance()
                && class_resolution.is_final
                && let Some(class) = context.codebase.get_class_like(fq_class_id.as_bytes())
            {
                TScalar::ClassLikeString(TClassLikeString::literal(class.original_name))
            } else if class_resolution.is_final
                || class_resolution.is_from_literal_class_string()
                || (class_resolution.is_named() && !is_of_using_class)
            {
                TScalar::ClassLikeString(TClassLikeString::literal(fq_class_id))
            } else {
                TScalar::ClassLikeString(TClassLikeString::of_type(
                    TClassLikeStringKind::Class,
                    class_resolution.get_object_type(context.codebase),
                ))
            }
        }
        None => {
            if let Some(generic_class_string) = generic_class_string {
                return Some(generic_class_string);
            }

            return Some(get_class_string());
        }
    };

    Some(TUnion::from_atomic(TAtomic::Scalar(class_string)))
}

/// Checks if a trait constant access is valid based on how the trait is referenced.
/// Valid accesses are via self, static, or $this (which resolve the trait in context).
/// Direct trait name access (e.g., `TraitName::CONSTANT`) is invalid.
///
/// Attribute arguments on the trait declaration are evaluated outside the trait body, so
/// even `self::CONSTANT` resolves the trait directly there and is rejected at runtime.
fn is_valid_trait_constant_access(origin: &ResolutionOrigin, inside_class_like_attribute: bool) -> bool {
    if inside_class_like_attribute {
        return false;
    }

    matches!(
        origin,
        // self::CONSTANT
        ResolutionOrigin::Named { is_self: true, .. }
        // parent::CONSTANT
        | ResolutionOrigin::Named { is_parent: true, .. }
        // static::CONSTANT
        | ResolutionOrigin::Static { .. }
        // $this::CONSTANT
        | ResolutionOrigin::Object { is_this: true, .. }
    )
}

const MAX_DESCENDANTS_FOR_LATE_BOUND_CONSTANTS: usize = 64;

/// The docblock type when there is one, else the inferred value, else the declared type.
fn class_constant_type(constant_metadata: &ClassLikeConstantMetadata) -> TUnion {
    if let Some(type_metadata) = &constant_metadata.type_metadata
        && type_metadata.from_docblock
    {
        return type_metadata.type_union.clone();
    }

    constant_metadata
        .inferred_type
        .clone()
        .or_else(|| constant_metadata.type_metadata.clone().map(|type_metadata| type_metadata.type_union))
        .unwrap_or_else(get_mixed)
}

/// Finds a constant or enum case by name within a class.
fn find_constant_in_class<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    metadata: &'ctx ClassLikeMetadata,
    const_name: Word,
    class_span: Span,
    const_span: Span,
    resolution_origin: &ResolutionOrigin,
) -> Option<ResolvedConstant>
where
    A: Arena,
{
    let inside_class_like_attribute = block_context.flags.inside_class_like_attribute();
    if metadata.kind.is_trait() && !is_valid_trait_constant_access(resolution_origin, inside_class_like_attribute) {
        let trait_name = metadata.original_name;

        let mut issue = Issue::error(format!("Cannot access trait constant `{trait_name}::{const_name}` directly."))
            .with_annotation(Annotation::primary(class_span).with_message(format!("`{trait_name}` is a trait")))
            .with_annotation(Annotation::secondary(const_span).with_message("Constant accessed here"));

        issue = if inside_class_like_attribute {
            issue
                .with_note(
                    "Attribute arguments are evaluated outside the trait body, so `self` resolves the trait directly here.",
                )
                .with_help(format!(
                    "Spell out a class that uses `{trait_name}`, or inline the value of `{const_name}`."
                ))
        } else {
            issue
                .with_note("Trait constants can only be accessed through classes that use the trait, or via self, static, or $this within the trait.")
                .with_help(format!("Access this constant through a class that uses `{trait_name}`, or use `self::{const_name}`, `static::{const_name}`, or `$this::{const_name}` instead."))
        };

        context.collector.report_with_code(IssueCode::DirectTraitConstantAccess, issue);
    }

    // Check for a defined constant
    if let Some(constant_metadata) =
        metadata.constants.get(&const_name).filter(|_| !metadata.enum_cases.contains_key(&const_name))
    {
        if !block_context.is_enclosing_scope_deprecated() {
            report_deprecated_class_constant(context, metadata, constant_metadata, const_span);
        }

        check_class_constant_visibility(
            context,
            block_context,
            metadata,
            constant_metadata,
            class_span.join(const_span),
            const_span,
        );

        let display = format!("{}::{}", metadata.original_name, const_name);
        crate::utils::availability::check_class_constant_availability(context, constant_metadata, &display, const_span);

        // Prefer the docblock type (@var) when it exists, as it reflects the user's
        // intended type. When type_metadata was merely copied from the type declaration
        // (they are equal), fall back to the more specific inferred type.
        let mut const_type = class_constant_type(constant_metadata);

        let late_bound = matches!(
            resolution_origin,
            ResolutionOrigin::Static { can_extend: true }
                | ResolutionOrigin::Object { .. }
                | ResolutionOrigin::AnyClassString
                | ResolutionOrigin::SpecificClassLikeString(_)
        ) && !metadata.flags.is_final()
            && !constant_metadata.flags.is_final();

        if late_bound && let Some(descendants) = context.codebase.all_class_like_descendants.get(&metadata.name) {
            if descendants.len() > MAX_DESCENDANTS_FOR_LATE_BOUND_CONSTANTS {
                const_type.widen_literals();
            } else {
                for descendant in descendants {
                    if let Some(descendant_constant) = context
                        .codebase
                        .get_class_like_by_name(*descendant)
                        .and_then(|descendant_metadata| descendant_metadata.constants.get(&const_name))
                    {
                        const_type = combine_union_types(
                            &const_type,
                            &class_constant_type(descendant_constant),
                            context.codebase,
                            CombinerOptions::default(),
                        );
                    }
                }
            }
        }

        expander::expand_union(
            context.codebase,
            &mut const_type,
            &TypeExpansionOptions {
                self_class: Some(metadata.name),
                static_class_type: if matches!(
                    resolution_origin,
                    ResolutionOrigin::Static { .. } | ResolutionOrigin::Object { is_this: true, .. }
                ) {
                    StaticClassType::Name(metadata.name)
                } else {
                    StaticClassType::Exact(metadata.name)
                },
                function_is_final: metadata.flags.is_final(),
                ..Default::default()
            },
        );

        if !late_bound || !constant_metadata.visibility.is_private() {
            const_type = constant_metadata.narrow_to_native_type(const_type, metadata.name, context.codebase);
        }

        return Some(ResolvedConstant {
            const_type,
            declaration: Some((MemberKind::ClassConstant, constant_metadata.span.subspan(0, const_name.len() as u32))),
        });
    }

    // Check for an enum case
    if metadata.kind.is_enum()
        && let Some(enum_case_metadata) = metadata.enum_cases.get(&const_name)
    {
        let display = format!("{}::{}", metadata.original_name, const_name);
        crate::utils::availability::check_enum_case_availability(context, enum_case_metadata, &display, const_span);

        if enum_case_metadata.flags.is_deprecated() {
            context.collector.report_with_code(
                IssueCode::DeprecatedClassConstant,
                Issue::warning(format!("Use of deprecated enum case `{display}`."))
                    .with_annotation(Annotation::primary(const_span).with_message("This enum case is deprecated"))
                    .with_help(format!("Check the documentation for `{display}` for a replacement.")),
            );
        }

        let const_type =
            TUnion::from_atomic(TAtomic::Object(TObject::Enum(TEnum::new_case(metadata.original_name, const_name))));

        return Some(ResolvedConstant {
            const_type,
            declaration: Some((MemberKind::EnumCase, enum_case_metadata.name_span)),
        });
    }

    for required_class in metadata.require_extends.iter().chain(metadata.require_implements.iter()) {
        let Some(required_metadata) = context.codebase.get_class_like(required_class.as_bytes()) else {
            continue;
        };

        if let Some(constant_metadata) = required_metadata.constants.get(&const_name) {
            if !block_context.is_enclosing_scope_deprecated() {
                report_deprecated_class_constant(context, required_metadata, constant_metadata, const_span);
            }

            check_class_constant_visibility(
                context,
                block_context,
                required_metadata,
                constant_metadata,
                class_span.join(const_span),
                const_span,
            );

            let mut const_type = if let Some(type_metadata) = &constant_metadata.type_metadata
                && type_metadata.from_docblock
            {
                type_metadata.type_union.clone()
            } else {
                constant_metadata
                    .inferred_type
                    .clone()
                    .or_else(|| constant_metadata.type_metadata.clone().map(|s| s.type_union))
                    .unwrap_or_else(get_mixed)
            };

            expander::expand_union(
                context.codebase,
                &mut const_type,
                &TypeExpansionOptions {
                    self_class: Some(required_metadata.name),
                    static_class_type: StaticClassType::Name(required_metadata.name),
                    function_is_final: required_metadata.flags.is_final(),
                    ..Default::default()
                },
            );

            return Some(ResolvedConstant {
                const_type,
                declaration: Some((
                    MemberKind::ClassConstant,
                    constant_metadata.span.subspan(0, const_name.len() as u32),
                )),
            });
        }

        if required_metadata.kind.is_enum()
            && let Some(enum_case) = required_metadata.enum_cases.get(&const_name)
        {
            let const_type = TUnion::from_atomic(TAtomic::Object(TObject::Enum(TEnum::new_case(
                required_metadata.original_name,
                const_name,
            ))));

            return Some(ResolvedConstant {
                const_type,
                declaration: Some((MemberKind::EnumCase, enum_case.name_span)),
            });
        }
    }

    if metadata.has_incomplete_hierarchy()
        || block_context.known_constants.contains(&concat_word!(b"::", const_name.as_bytes()))
    {
        return Some(ResolvedConstant { const_type: get_mixed(), declaration: None });
    }

    // Not found, report error.
    report_non_existent_constant(context, metadata, const_name, class_span, const_span);
    None
}

fn report_deprecated_class_constant<A>(
    context: &mut Context<'_, '_, A>,
    class_metadata: &ClassLikeMetadata,
    constant_metadata: &ClassLikeConstantMetadata,
    span: Span,
) where
    A: Arena,
{
    if !constant_metadata.flags.is_deprecated() {
        return;
    }

    let name = format!("{}::{}", class_metadata.original_name, constant_metadata.name);
    context.collector.report_with_code(
        IssueCode::DeprecatedClassConstant,
        Issue::warning(format!("Use of deprecated class constant `{name}`."))
            .with_annotation(Annotation::primary(span).with_message("This class constant is deprecated"))
            .with_help(format!("Check the documentation for `{name}` for a replacement.")),
    );
}

/// Reports an error for a class-like that cannot be found in the codebase.
fn report_non_existent_class<A>(context: &mut Context<'_, '_, A>, classname: Word, class_span: Span)
where
    A: Arena,
{
    let classname = display_class_like_name(context, classname);

    context.collector.report_with_code(
        IssueCode::NonExistentClassLike,
        Issue::error(format!("Class, interface, enum, or trait `{classname}` not found."))
            .with_annotation(
                Annotation::primary(class_span)
                    .with_message(format!("`{classname}` is not defined or cannot be found")),
            )
            .with_help(
                "Ensure the name is correct, including its namespace, and that it's properly defined and autoloadable.",
            ),
    );
}

fn report_non_existent_constant<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    metadata: &'ctx ClassLikeMetadata,
    const_name: Word,
    class_span: Span,
    const_span: Span,
) where
    A: Arena,
{
    let class_kind_str = metadata.kind.as_str();
    let class_str = &metadata.original_name;

    let (main_message, primary_annotation_message) = if metadata.kind.is_enum() {
        (
            format!("Enum constant or case `{const_name}` does not exist."),
            format!("Constant or case `{const_name}` not found in enum `{class_str}`"),
        )
    } else {
        (
            format!("Class-like constant `{const_name}` does not exist."),
            format!("Constant `{const_name}` not found in `{class_str}`"),
        )
    };

    context.collector.report_with_code(
        IssueCode::NonExistentClassConstant,
        Issue::error(main_message)
            .with_annotation(Annotation::primary(const_span).with_message(primary_annotation_message))
            .with_annotation(
                Annotation::secondary(class_span).with_message(format!("On this {class_kind_str} `{class_str}`")),
            )
            .with_help(format!(
                "Check for typos or ensure `{const_name}` is defined in `{class_str}` or its ancestors/interfaces.",
            )),
    );
}

/// Reports a warning when a constant is accessed on an ambiguous type like `object` or `class-string`.
fn report_ambiguous_constant_access<'arena, A>(context: &mut Context<'_, 'arena, A>, class_expr: &Expression<'arena>)
where
    A: Arena,
{
    context.collector.report_with_code(
        IssueCode::AmbiguousClassLikeConstantAccess,
        Issue::warning("Cannot reliably determine class for constant access due to an ambiguous type.")
            .with_annotation(
                Annotation::primary(class_expr.span())
                    .with_message("This expression does not specify a concrete class"),
            )
            .with_note("To fetch a class constant, the specific class must be known. General types like `object` or a generic `class-string` are too ambiguous for static analysis to verify constant existence.")
            .with_help("Provide a more specific type for the class expression (e.g., `MyClass`), or use `instanceof` checks to narrow it down before accessing constants."),
    );
}
