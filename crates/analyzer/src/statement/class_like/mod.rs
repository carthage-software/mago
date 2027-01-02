use foldhash::HashMap;
use foldhash::HashSet;
use foldhash::fast::RandomState;
use indexmap::IndexMap;
use itertools::Itertools;
use mago_allocator::Arena;
use std::borrow::Cow;
use std::sync::Arc;

use mago_bytes::BytesDisplay;
use mago_codex::context::ScopeContext;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::class_like_constant::ClassLikeConstantMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::metadata::property::PropertyMetadata;
use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::reference::ReferenceOrigin;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::r#enum::TEnum;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::expander::expand_union;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_null;
use mago_codex::ttype::intersect_union_types;
use mago_codex::ttype::store_ints_as_floats;
use mago_codex::ttype::template::GenericTemplate;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::definition_type_replacer;
use mago_codex::ttype::template::definition_type_replacer::DefinitionReplacementOptions;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_codex::visibility::Visibility;
use mago_names::kind::NameKind;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::comments::docblock::PrecedingDocblocks;
use mago_syntax::cst::Class;
use mago_syntax::cst::ClassLikeMember;
use mago_syntax::cst::Enum;
use mago_syntax::cst::EnumCaseItem;
use mago_syntax::cst::Extends;
use mago_syntax::cst::Identifier;
use mago_syntax::cst::Implements;
use mago_syntax::cst::Interface;
use mago_syntax::cst::Property;
use mago_syntax::cst::Trait;
use mago_syntax::cst::TraitUse;
use mago_syntax::cst::TraitUseAdaptation;
use mago_syntax::cst::TraitUseMethodReference;
use mago_syntax::cst::TraitUseSpecification;
use mago_word::Word;
use mago_word::ascii_lowercase_word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::plugin::context::HookContext;
use crate::statement::attributes::analyze_class_like_attributes;
use crate::statement::class_like::method_signature::SignatureCompatibilityIssue;
use crate::statement::function_like::check_type_metadata;
use crate::utils::missing_type_hints;
use crate::utils::template::check_template_arguments;
use crate::utils::template::check_template_definitions;

pub mod constant;
pub mod enum_case;
pub mod initialization;
pub mod method;
pub mod method_signature;
pub mod override_attribute;
pub mod property;
pub mod unused_members;

/// Reports a duplicate definition issue for class-like types.
fn report_duplicate_definition<A>(
    context: &mut Context<'_, '_, A>,
    title: &str,
    kind: &str,
    name: &[u8],
    duplicate_span: Span,
    original_span: Span,
) where
    A: Arena,
{
    let name = BytesDisplay(name);
    context.collector.report_with_code(
        IssueCode::DuplicateDefinition,
        Issue::error(format!("{title} `{name}` is already defined elsewhere."))
            .with_annotation(
                Annotation::primary(duplicate_span).with_message(format!("Duplicate {kind} definition here")),
            )
            .with_annotation(Annotation::secondary(original_span).with_message(format!("Original {kind} defined here")))
            .with_note("Each class, interface, trait, or enum must have a unique name within the same namespace.")
            .with_note("The duplicate definition will be ignored during analysis.")
            .with_help(
                "Consider using namespaces to avoid naming conflicts, or remove one of the duplicate definitions.",
            ),
    );
}

/// Helper function to check if a child type is compatible with (contained by) a parent type.
///
/// This is a convenience wrapper around `union_comparator::is_contained_by` with standard
/// settings for inheritance checks (no null/false ignoring, not inside assertion).
#[inline]
fn is_type_compatible(codebase: &CodebaseMetadata, child: &TUnion, parent: &TUnion) -> bool {
    union_comparator::is_contained(codebase, child, parent)
}

/// Checks whether a child's property type violates the variance rules imposed by the parent.
///
/// - When the parent has only a `get` hook, covariance (declaring narrower than parent) is allowed.
/// - When the parent has only a `set` hook, contravariance (declaring wider than parent) is allowed.
/// - Otherwise, invariance is required.
/// - Types incomparable with the parent's are invalid under any variance.
///
/// Returns `true` when the declaring type is incompatible with the parent under these rules.
#[inline]
fn is_property_type_variance_invalid(
    codebase: &CodebaseMetadata,
    declaring_type: &TUnion,
    parent_type: &TUnion,
    parent_only_get: bool,
    parent_only_set: bool,
) -> bool {
    let declaring_is_subtype_of_parent = is_type_compatible(codebase, declaring_type, parent_type);
    let parent_is_subtype_of_declaring = is_type_compatible(codebase, parent_type, declaring_type);

    let declaring_is_narrower = declaring_is_subtype_of_parent && !parent_is_subtype_of_declaring;
    let declaring_is_wider = parent_is_subtype_of_declaring && !declaring_is_subtype_of_parent;
    let incomparable = !declaring_is_subtype_of_parent && !parent_is_subtype_of_declaring;

    incomparable || (declaring_is_wider && !parent_only_set) || (declaring_is_narrower && !parent_only_get)
}

/// Rewrites a type declared by `parent_class_name` in terms of the child's own templates,
/// substituting the arguments the child supplies through `@extends`.
///
/// Inherited property types are already localized this way, so the parent's type has to be
/// localized too before the two can be compared.
#[inline]
fn localize_parent_type(
    codebase: &CodebaseMetadata,
    class_like_metadata: &ClassLikeMetadata,
    parent_class_name: Word,
    parent_type: &TUnion,
) -> TUnion {
    let Some(mapping) = class_like_metadata.template_extended_parameters.get(&parent_class_name) else {
        return parent_type.clone();
    };

    let mut template_result = TemplateResult::default();
    for (template_name, concrete_type) in mapping {
        template_result.add_lower_bound(
            *template_name,
            GenericParent::ClassLike(parent_class_name),
            concrete_type.clone(),
        );
    }

    inferred_type_replacer::replace(parent_type, &template_result, codebase)
}

/// Represents different types of property conflicts between traits
#[derive(Debug)]
enum PropertyConflict {
    Visibility(Visibility, Visibility, Visibility, Visibility),
    Static(bool, bool),
    Readonly(bool, bool),
    Type(Option<Word>, Option<Word>),
    Default(Option<Word>, Option<Word>),
    HookedProperty,
}

impl PropertyConflict {
    fn describe(&self) -> String {
        match self {
            PropertyConflict::Visibility(r1, w1, r2, w2) => {
                let p1_vis = if r1 == w1 { r1.to_string() } else { format!("{r1} {w1}(set)") };
                let p2_vis = if r2 == w2 { r2.to_string() } else { format!("{r2} {w2}(set)") };
                format!("visibility differs ({p1_vis} vs {p2_vis})")
            }
            PropertyConflict::Static(s1, s2) => {
                let p1_mod = if *s1 { "static" } else { "instance" };
                let p2_mod = if *s2 { "static" } else { "instance" };
                format!("static modifier differs ({p1_mod} vs {p2_mod})")
            }
            PropertyConflict::Readonly(r1, r2) => {
                let p1_mod = if *r1 { "readonly" } else { "not readonly" };
                let p2_mod = if *r2 { "readonly" } else { "not readonly" };
                format!("readonly modifier differs ({p1_mod} vs {p2_mod})")
            }
            PropertyConflict::Type(t1, t2) => match (t1, t2) {
                (Some(type1), Some(type2)) => format!("type declaration differs ({type1} vs {type2})"),
                (Some(type1), None) => format!("type declaration differs ({type1} vs untyped)"),
                (None, Some(type2)) => format!("type declaration differs (untyped vs {type2})"),
                #[allow(clippy::unreachable)]
                (None, None) => unreachable!(),
            },
            PropertyConflict::Default(d1, d2) => match (d1, d2) {
                (Some(def1), Some(def2)) => format!("default value differs ({def1} vs {def2})"),
                (Some(def1), None) => format!("default value differs ({def1} vs no default)"),
                (None, Some(def2)) => format!("default value differs (no default vs {def2})"),
                #[allow(clippy::unreachable)]
                (None, None) => unreachable!(),
            },
            PropertyConflict::HookedProperty => {
                "conflict resolution between hooked properties is not supported".to_string()
            }
        }
    }

    fn get_issue_code(&self) -> IssueCode {
        match self {
            PropertyConflict::Visibility(_, _, _, _) => IssueCode::IncompatiblePropertyVisibility,
            PropertyConflict::Static(_, _) => IssueCode::IncompatiblePropertyStatic,
            PropertyConflict::Readonly(_, _) => IssueCode::IncompatiblePropertyReadonly,
            PropertyConflict::Type(_, _) => IssueCode::IncompatiblePropertyType,
            PropertyConflict::Default(_, _) => IssueCode::IncompatiblePropertyDefault,
            PropertyConflict::HookedProperty => IssueCode::IncompatiblePropertyOverride,
        }
    }
}

/// Checks if a type union contains a reference to a specific template parameter.
pub(crate) fn type_contains_template_param(type_union: &TUnion, param_name: Word, defining_class: Word) -> bool {
    use mago_codex::ttype::TypeRef;

    type_union.types.iter().any(|atomic| {
        if let TAtomic::GenericParameter(TGenericParameter {
            parameter_name,
            defining_entity: GenericParent::ClassLike(class_name),
            ..
        }) = atomic
            && *parameter_name == param_name
            && *class_name == defining_class
        {
            return true;
        }

        if let TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
            parameter_name,
            defining_entity: GenericParent::ClassLike(class_name),
            ..
        })) = atomic
            && *parameter_name == param_name
            && *class_name == defining_class
        {
            return true;
        }

        atomic.get_all_child_nodes().iter().any(|node| match node {
            TypeRef::Atomic(TAtomic::GenericParameter(gp)) => {
                gp.parameter_name == param_name
                    && matches!(gp.defining_entity, GenericParent::ClassLike(c) if c == defining_class)
            }
            TypeRef::Atomic(TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
                parameter_name,
                defining_entity,
                ..
            }))) => {
                *parameter_name == param_name
                    && matches!(defining_entity, GenericParent::ClassLike(c) if *c == defining_class)
            }
            TypeRef::Union(u) => type_contains_template_param(u, param_name, defining_class),
            _ => false,
        })
    })
}

/// Checks for unused template parameters in a class-like declaration.
///
/// A template parameter is considered "used" if it appears in:
/// - A property type
/// - A method parameter type
/// - A method return type
/// - An `@extends`, `@implements`, or `@use` annotation
fn check_unused_template_parameters<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
) where
    A: Arena,
{
    if !context.settings.find_unused_definitions {
        return;
    }

    if class_like_metadata.template_types.is_empty() {
        return;
    }

    let class_name = class_like_metadata.name;
    let class_original_name = class_like_metadata.original_name;
    let class_kind_str = class_like_metadata.kind.as_str();
    let class_name_span = class_like_metadata.name_span.unwrap_or(class_like_metadata.span);

    'templates: for (template_name, _) in &class_like_metadata.template_types {
        if template_name.as_bytes().starts_with(b"_") {
            continue;
        }

        for extended_params in class_like_metadata.template_extended_parameters.values() {
            for (_param_name, param_type) in extended_params {
                if type_contains_template_param(param_type, *template_name, class_name) {
                    continue 'templates;
                }
            }
        }

        for type_alias in class_like_metadata.type_aliases.values() {
            if type_contains_template_param(&type_alias.type_union, *template_name, class_name) {
                continue 'templates;
            }
        }

        if class_like_metadata
            .mixins
            .iter()
            .chain(&class_like_metadata.yield_type)
            .chain(class_like_metadata.magic_properties.values().filter_map(|property| property.type_metadata.as_ref()))
            .any(|type_metadata| type_contains_template_param(&type_metadata.type_union, *template_name, class_name))
        {
            continue 'templates;
        }

        for property_metadata in class_like_metadata.properties.values() {
            if let Some(type_metadata) = &property_metadata.type_metadata
                && type_contains_template_param(&type_metadata.type_union, *template_name, class_name)
            {
                continue 'templates;
            }
        }

        for method_id in class_like_metadata.declaring_method_ids.values() {
            let Some(function_like) = context.codebase.get_method_by_id(method_id) else {
                continue;
            };

            // Check parameters
            for param in &function_like.parameters {
                if let Some(type_metadata) = &param.type_metadata
                    && type_contains_template_param(&type_metadata.type_union, *template_name, class_name)
                {
                    continue 'templates;
                }

                if let Some(type_metadata) = &param.closure_this_type
                    && type_contains_template_param(&type_metadata.type_union, *template_name, class_name)
                {
                    continue 'templates;
                }
            }

            if function_like
                .parameters
                .iter()
                .filter_map(|parameter| parameter.out_type.as_ref())
                .chain(function_like.thrown_types.iter())
                .any(|type_metadata| {
                    type_contains_template_param(&type_metadata.type_union, *template_name, class_name)
                })
                || function_like
                    .assertions
                    .values()
                    .chain(function_like.if_true_assertions.values())
                    .chain(function_like.if_false_assertions.values())
                    .flatten()
                    .filter_map(|assertion| assertion.get_type())
                    .any(|atomic| {
                        type_contains_template_param(&TUnion::from_atomic(atomic.clone()), *template_name, class_name)
                    })
            {
                continue 'templates;
            }

            // Check return type
            if let Some(return_type_metadata) = &function_like.return_type_metadata
                && type_contains_template_param(&return_type_metadata.type_union, *template_name, class_name)
            {
                continue 'templates;
            }
        }

        // Report warning if template parameter is unused
        context.collector.report_with_code(
            IssueCode::UnusedTemplateParameter,
            Issue::warning(format!(
                "Template parameter `{template_name}` is never used in {class_kind_str} `{class_original_name}`."
            ))
            .with_annotation(
                Annotation::primary(class_name_span)
                    .with_message(format!("Template `{template_name}` is defined on this {class_kind_str} but never referenced")),
            )
            .with_help(format!(
                "Remove the unused `@template {template_name}` from the docblock, or use it in a property, method signature, or inherited type."
            )),
        );
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Class<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let name = context.resolved_names.get(&self.name);
        let Some(class_like_metadata) = context.codebase.get_class_like(name) else {
            tracing::warn!("Class {} not found in codebase", BytesDisplay(name));

            return Ok(());
        };

        analyze_class_like_attributes(context, artifacts, self.attribute_lists.as_slice(), class_like_metadata)?;

        if class_like_metadata.span != self.span() {
            report_duplicate_definition(context, "Class", "class", name, self.span(), class_like_metadata.span);
            return Ok(());
        }

        // Call plugin on_enter_class hooks
        if context.plugin_registry.has_class_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.on_enter_class(self, class_like_metadata, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        analyze_class_like(
            context,
            artifacts,
            Some(self.name.span),
            self.span(),
            self.extends.as_ref(),
            self.implements.as_ref(),
            class_like_metadata,
            self.members.as_slice(),
        )?;

        if context.settings.enforce_class_finality
            && !class_like_metadata.flags.is_final()
            && !class_like_metadata.flags.is_abstract()
            && !class_like_metadata.flags.is_public_api()
            && class_like_metadata.child_class_likes.as_ref().is_none_or(|children| children.is_empty())
        {
            context.collector.report_with_code(
                IssueCode::ClassMustBeFinal,
                Issue::warning(format!("Class `{}` should be declared `final`.", class_like_metadata.original_name))
                    .with_annotation(
                        Annotation::primary(self.name.span)
                            .with_message("This class is not `final`, `abstract`, or marked with `@api`."),
                    )
                    .with_help(
                        "Declare the class as `final` to prevent inheritance, as `abstract` if it is meant to be extended, or add the `@api` tag to its docblock if backward compatibility must be preserved.",
                    ),
            );
        }

        if context.settings.require_api_or_internal
            && class_like_metadata.flags.is_abstract()
            && !class_like_metadata.flags.is_public_api()
            && !class_like_metadata.flags.is_internal()
        {
            context.collector.report_with_code(
                IssueCode::MissingApiOrInternal,
                Issue::warning(format!(
                    "Abstract class `{}` is missing an `@api` or `@internal` annotation.",
                    class_like_metadata.original_name,
                ))
                .with_annotation(
                    Annotation::primary(self.name.span)
                        .with_message("This abstract class does not declare its extensibility intent."),
                )
                .with_help(
                    "Add `@api` to indicate the class is part of the public API and may be extended by consumers, or `@internal` to indicate it is for internal use only.",
                ),
            );
        }

        override_attribute::check_override_attribute(class_like_metadata, self.members.as_slice(), context);

        let should_check_unused = 'check_unused: {
            if !context.settings.find_unused_definitions {
                break 'check_unused false;
            }

            if class_like_metadata.flags.is_unchecked() || class_like_metadata.has_incomplete_hierarchy() {
                break 'check_unused false;
            }

            if !context.settings.diff {
                break 'check_unused true;
            }

            if context.codebase.safe_symbols.contains(&class_like_metadata.name) {
                break 'check_unused false;
            }

            true
        };

        if should_check_unused {
            let additional_symbol_references = context.additional_symbol_references;
            let unused_members = unused_members::check_unused_members_with_transitivity(
                class_like_metadata.name,
                self.span(),
                class_like_metadata,
                &artifacts.symbol_references,
                additional_symbol_references,
                context,
            );

            unused_members::check_write_only_properties(
                class_like_metadata.name,
                self.span(),
                class_like_metadata,
                &artifacts.symbol_references,
                additional_symbol_references,
                &unused_members,
                context,
            );
        }

        // Call plugin on_leave_class hooks
        if context.plugin_registry.has_class_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.on_leave_class(self, class_like_metadata, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Interface<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let name = context.resolved_names.get(&self.name);
        let Some(class_like_metadata) = context.codebase.get_class_like(name) else {
            tracing::warn!("Interface {} not found in codebase", BytesDisplay(name));

            return Ok(());
        };

        analyze_class_like_attributes(context, artifacts, self.attribute_lists.as_slice(), class_like_metadata)?;

        if class_like_metadata.span != self.span() {
            report_duplicate_definition(context, "Interface", "interface", name, self.span(), class_like_metadata.span);
            return Ok(());
        }

        // Call plugin on_enter_interface hooks
        if context.plugin_registry.has_interface_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.on_enter_interface(self, class_like_metadata, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        analyze_class_like(
            context,
            artifacts,
            Some(self.name.span),
            self.span(),
            self.extends.as_ref(),
            None,
            class_like_metadata,
            self.members.as_slice(),
        )?;

        if context.settings.require_api_or_internal
            && !class_like_metadata.flags.is_public_api()
            && !class_like_metadata.flags.is_internal()
        {
            context.collector.report_with_code(
                IssueCode::MissingApiOrInternal,
                Issue::warning(format!(
                    "Interface `{}` is missing an `@api` or `@internal` annotation.",
                    class_like_metadata.original_name,
                ))
                .with_annotation(
                    Annotation::primary(self.name.span)
                        .with_message("This interface does not declare its extensibility intent."),
                )
                .with_help(
                    "Add `@api` to indicate the interface is part of the public API and may be implemented by consumers, or `@internal` to indicate it is for internal use only.",
                ),
            );
        }

        override_attribute::check_override_attribute(class_like_metadata, self.members.as_slice(), context);

        // Call plugin on_leave_interface hooks
        if context.plugin_registry.has_interface_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.on_leave_interface(self, class_like_metadata, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Trait<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let name = context.resolved_names.get(&self.name);
        let Some(class_like_metadata) = context.codebase.get_class_like(name) else {
            tracing::warn!("Trait {} not found in codebase", BytesDisplay(name));

            return Ok(());
        };

        analyze_class_like_attributes(context, artifacts, self.attribute_lists.as_slice(), class_like_metadata)?;

        if class_like_metadata.span != self.span() {
            report_duplicate_definition(context, "Trait", "trait", name, self.span(), class_like_metadata.span);
            return Ok(());
        }

        // Call plugin on_enter_trait hooks
        if context.plugin_registry.has_trait_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.on_enter_trait(self, class_like_metadata, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        analyze_class_like(
            context,
            artifacts,
            Some(self.name.span),
            self.span(),
            None,
            None,
            class_like_metadata,
            self.members.as_slice(),
        )?;

        if context.settings.require_api_or_internal
            && !class_like_metadata.flags.is_public_api()
            && !class_like_metadata.flags.is_internal()
        {
            context.collector.report_with_code(
                IssueCode::MissingApiOrInternal,
                Issue::warning(format!(
                    "Trait `{}` is missing an `@api` or `@internal` annotation.",
                    class_like_metadata.original_name,
                ))
                .with_annotation(
                    Annotation::primary(self.name.span)
                        .with_message("This trait does not declare its extensibility intent."),
                )
                .with_help(
                    "Add `@api` to indicate the trait is part of the public API and may be used by consumers, or `@internal` to indicate it is for internal use only.",
                ),
            );
        }

        override_attribute::check_override_attribute(class_like_metadata, self.members.as_slice(), context);

        // Call plugin on_leave_trait hooks
        if context.plugin_registry.has_trait_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.on_leave_trait(self, class_like_metadata, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Enum<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let name = context.resolved_names.get(&self.name);
        let Some(class_like_metadata) = context.codebase.get_class_like(name) else {
            tracing::warn!("Enum {} not found in codebase", BytesDisplay(name));

            return Ok(());
        };

        analyze_class_like_attributes(context, artifacts, self.attribute_lists.as_slice(), class_like_metadata)?;

        if class_like_metadata.span != self.span() {
            report_duplicate_definition(context, "Enum", "enum", name, self.span(), class_like_metadata.span);
            return Ok(());
        }

        // Call plugin on_enter_enum hooks
        if context.plugin_registry.has_enum_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.on_enter_enum(self, class_like_metadata, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        analyze_class_like(
            context,
            artifacts,
            Some(self.name.span),
            self.span(),
            None,
            self.implements.as_ref(),
            class_like_metadata,
            self.members.as_slice(),
        )?;

        check_duplicate_enum_case_values(context, artifacts, name, self);

        override_attribute::check_override_attribute(class_like_metadata, self.members.as_slice(), context);

        if context.settings.find_unused_definitions
            && !class_like_metadata.flags.is_unchecked()
            && !class_like_metadata.has_incomplete_hierarchy()
        {
            let additional_symbol_references = context.additional_symbol_references;
            unused_members::check_unused_members_with_transitivity(
                class_like_metadata.name,
                self.span(),
                class_like_metadata,
                &artifacts.symbol_references,
                additional_symbol_references,
                context,
            );
        }

        // Call plugin on_leave_enum hooks
        if context.plugin_registry.has_enum_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.on_leave_enum(self, class_like_metadata, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        Ok(())
    }
}

fn check_duplicate_enum_case_values<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    artifacts: &AnalysisArtifacts,
    enum_name: &[u8],
    r#enum: &Enum<'arena>,
) where
    A: Arena,
{
    let enum_name = BytesDisplay(enum_name);
    let mut seen: Vec<(Word, &[u8], Span)> = Vec::new();

    for member in &r#enum.members {
        let ClassLikeMember::EnumCase(case) = member else {
            continue;
        };

        let EnumCaseItem::Backed(item) = &case.item else {
            continue;
        };

        let case_name = item.name.value;

        let Some(value_type) = artifacts.get_expression_type(item.value) else {
            continue;
        };

        if !value_type.is_single() {
            continue;
        }

        let atomic = value_type.get_single();
        let is_literal = match atomic {
            TAtomic::Scalar(s) => s.is_literal_value(),
            _ => false,
        };

        if !is_literal {
            continue;
        }

        let value_id = value_type.get_id();
        let value_span = item.value.span();

        if let Some((_, prev_case_name, prev_span)) = seen.iter().find(|(id, _, _)| *id == value_id) {
            let case_name_disp = BytesDisplay(case_name);
            let prev_case_name_disp = BytesDisplay(prev_case_name);
            context.collector.report_with_code(
                IssueCode::DuplicateEnumCaseValue,
                Issue::error(format!(
                    "Duplicate value in enum `{enum_name}`: case `{case_name_disp}` has the same value as case `{prev_case_name_disp}`."
                ))
                .with_annotation(
                    Annotation::primary(value_span).with_message("This value is a duplicate"),
                )
                .with_annotation(
                    Annotation::secondary(*prev_span)
                        .with_message(format!("Case `{prev_case_name_disp}` already uses this value")),
                )
                .with_help("Each case in a backed enum must have a unique value."),
            );
        } else {
            seen.push((value_id, case_name, value_span));
        }
    }
}

pub(crate) fn analyze_class_like<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    artifacts: &mut AnalysisArtifacts,
    name_span: Option<Span>,
    declaration_span: Span,
    extends_ast: Option<&'ast Extends<'arena>>,
    implements_ast: Option<&'ast Implements<'arena>>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    members: &'ast [ClassLikeMember<'arena>],
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    if context.settings.diff && context.codebase.safe_symbols.contains(&class_like_metadata.name) {
        return Ok(());
    }

    for parent_class in &class_like_metadata.all_parent_classes {
        artifacts.symbol_references.add_symbol_reference_to_symbol(class_like_metadata.name, *parent_class, true);
    }

    for parent_interface in &class_like_metadata.all_parent_interfaces {
        artifacts.symbol_references.add_symbol_reference_to_symbol(class_like_metadata.name, *parent_interface, true);
    }

    for trait_name in &class_like_metadata.used_traits {
        artifacts.symbol_references.add_symbol_reference_to_symbol(class_like_metadata.name, *trait_name, true);
    }

    if class_like_metadata.flags.is_unchecked() {
        return Ok(());
    }

    context.prepare_class_initializers(class_like_metadata)?;

    let name = &class_like_metadata.original_name;

    let mut checked_signatures: HashSet<(Word, Word)> = HashSet::default();

    check_class_like_extends(context, class_like_metadata, extends_ast);
    check_class_like_implements(context, class_like_metadata, implements_ast, &mut checked_signatures);

    for member in members {
        if let ClassLikeMember::TraitUse(used_trait) = member {
            check_class_like_use(context, class_like_metadata, used_trait);
            check_trait_use_adaptations(context, class_like_metadata, used_trait);
        }
    }

    check_trait_method_collisions(context, class_like_metadata);

    let has_complete_hierarchy = !class_like_metadata.has_incomplete_hierarchy();

    if has_complete_hierarchy && !class_like_metadata.kind.is_trait() && !class_like_metadata.flags.is_abstract() {
        for (method_name, method_id) in &class_like_metadata.declaring_method_ids {
            if class_like_metadata.kind.is_enum() {
                if method_name.as_bytes().eq_ignore_ascii_case(b"cases") {
                    continue;
                }

                if class_like_metadata.enum_type.is_some()
                    && (method_name.as_bytes().eq_ignore_ascii_case(b"from")
                        || method_name.as_bytes().eq_ignore_ascii_case(b"tryFrom"))
                {
                    continue;
                }
            }

            let Some(mut function_like) = context.codebase.get_method_by_id(method_id) else {
                continue;
            };

            let mut method_id = method_id;
            if function_like.flags.is_magic_method()
                && let Some((abstract_id, abstract_method)) =
                    abstract_method_behind_pseudo_method(context.codebase, class_like_metadata, *method_name)
            {
                method_id = abstract_id;
                function_like = abstract_method;
            }

            let Some(method_metadata) = function_like.method_metadata.as_ref() else {
                continue;
            };

            if method_metadata.is_abstract && !function_like.flags.is_magic_method() {
                let Some(declaring_class_like_metadata) =
                    context.codebase.get_class_like_by_name(method_id.get_class_name())
                else {
                    continue;
                };

                let fqcn = declaring_class_like_metadata.original_name;
                let method_span = function_like.name_span.unwrap_or(function_like.span);

                context.collector.report_with_code(
                    IssueCode::UnimplementedAbstractMethod,
                    Issue::error(format!(
                        "Class `{name}` does not implement the abstract method `{method_name}`.",
                    ))
                    .with_annotation(
                        Annotation::primary(name_span.unwrap_or(declaration_span))
                            .with_message(format!("`{name}` is not abstract and must implement this method")),
                    )
                    .with_annotation(
                        Annotation::secondary(method_span).with_message(
                            format!("`{fqcn}::{method_name}` is defined as abstract here")
                        ),
                    )
                    .with_note("When a concrete class extends an abstract class or implements an interface, it must provide an implementation for all inherited abstract methods.".to_string())
                    .with_help(format!(
                        "You can either implement the `{method_name}` method in `{name}`, or declare `{name}` as an abstract class.",
                    )),
                );
            }
        }

        for property_name in class_like_metadata.declaring_property_ids.keys() {
            let current_property = class_like_metadata.properties.get(property_name);

            for parent_fqcn in class_like_metadata
                .all_parent_classes
                .iter()
                .chain(class_like_metadata.all_parent_interfaces.iter())
                .chain(class_like_metadata.used_traits.iter())
            {
                let Some(parent_metadata) = context.codebase.get_class_like_by_name(*parent_fqcn) else {
                    continue;
                };

                let Some(parent_property) = parent_metadata.properties.get(property_name) else {
                    continue;
                };

                for (hook_name, hook_metadata) in &parent_property.hooks {
                    if !hook_metadata.is_abstract {
                        continue;
                    }

                    let is_implemented = current_property
                        .map(|p| {
                            if p.hooks.is_empty() {
                                !p.flags.is_virtual_property()
                            } else {
                                // Property has hooks - check if the specific hook is implemented
                                if p.hooks.get(hook_name).is_some_and(|h| !h.is_abstract) {
                                    return true;
                                }

                                !p.flags.is_virtual_property()
                            }
                        })
                        .unwrap_or_else(|| {
                            let mut all_parent_class = class_like_metadata
                                .all_parent_classes
                                .iter()
                                .chain(class_like_metadata.used_traits.iter());

                            all_parent_class.any(|parent_class_fqcn| {
                                context
                                    .codebase
                                    .get_class_like_by_name(*parent_class_fqcn)
                                    .and_then(|parent| parent.properties.get(property_name))
                                    .is_some_and(|prop| {
                                        if prop.hooks.get(hook_name).is_some_and(|h| !h.is_abstract) {
                                            return true;
                                        }

                                        !prop.flags.is_virtual_property()
                                    })
                            })
                        });

                    if !is_implemented {
                        let fqcn = parent_metadata.original_name;
                        let hook_span = hook_metadata.span;

                        context.collector.report_with_code(
                            IssueCode::UnimplementedAbstractPropertyHook,
                            Issue::error(format!(
                                "Class `{name}` does not implement the abstract property hook `{property_name}::{hook_name}()`.",
                            ))
                            .with_annotation(
                                Annotation::primary(name_span.unwrap_or(declaration_span))
                                    .with_message(format!("`{name}` is not abstract and must implement this hook")),
                            )
                            .with_annotation(
                                Annotation::secondary(hook_span).with_message(
                                    format!("`{fqcn}::{property_name}::{hook_name}()` is defined as abstract here")
                                ),
                            )
                            .with_note("When a concrete class extends an abstract class or implements an interface, it must provide an implementation for all inherited abstract property hooks.".to_string())
                            .with_help(format!(
                                "You can either implement the `{hook_name}` hook for property `{property_name}` in `{name}`, or declare `{name}` as an abstract class.",
                            )),
                        );
                    }
                }
            }
        }
    }

    if !class_like_metadata.kind.is_trait() {
        check_abstract_method_signatures(context, class_like_metadata, &mut checked_signatures);
        check_trait_method_conflicts(context, class_like_metadata, members);
    }

    check_trait_property_conflicts(context, class_like_metadata, members);
    check_readonly_class_trait_properties(context, class_like_metadata, members);
    check_template_variance_positions(context, class_like_metadata);
    check_uninhabitable_diamonds(context, class_like_metadata);

    if !class_like_metadata.template_types.is_empty() {
        for (template_name, _) in &class_like_metadata.template_types {
            let (resolved_template_name, _) = context.scope.resolve(NameKind::Default, template_name);
            if let Some(conflicting_class) = context.codebase.get_class_like(&resolved_template_name) {
                let conflicting_name = &conflicting_class.name;
                let conflicting_class_span = conflicting_class.name_span.unwrap_or(conflicting_class.span);

                context.collector.report_with_code(
                    IssueCode::NameAlreadyInUse,
                    Issue::error(format!(
                        "In class `{name}`, the template parameter `{template_name}` conflicts with an existing class.",
                    ))
                    .with_annotation(
                        Annotation::primary(name_span.unwrap_or(declaration_span))
                            .with_message("The docblock for this class defines the conflicting template parameter"),
                    )
                    .with_annotation(
                        Annotation::secondary(conflicting_class_span)
                            .with_message(format!("The conflicting type `{conflicting_name}` is defined here")),
                    )
                    .with_note("Template parameter names (from `@template`) must not conflict with existing classes, interfaces, enums, or traits in the same scope.")
                    .with_help(format!(
                        "In the docblock for the `{name}` type, rename the `@template {template_name}` parameter to avoid this naming collision.",
                    )),
                );
            }
        }
    }

    if has_complete_hierarchy {
        check_unused_template_parameters(context, class_like_metadata);
    }
    check_class_like_properties(context, class_like_metadata);
    override_attribute::check_property_override_attributes(class_like_metadata, context);
    override_attribute::check_constant_override_attributes(class_like_metadata, context);
    check_docblock_declared_members(context, class_like_metadata, declaration_span);
    check_template_definitions(context, &class_like_metadata.template_types, name_span.unwrap_or(declaration_span));

    let mut scope = ScopeContext::new(ReferenceOrigin::Symbol((class_like_metadata.name, mago_word::empty_word())));
    scope.set_class_like(Some(class_like_metadata));
    scope.set_static(true);

    let mut block_context = BlockContext::new(scope, context.settings.register_super_globals);

    for member in members {
        match member {
            ClassLikeMember::Constant(class_like_constant) => {
                if context.settings.diff
                    && let Some(item) = class_like_constant.items.first()
                {
                    let constant_name = word(item.name.value);
                    if context.codebase.safe_symbol_members.contains(&(class_like_metadata.name, constant_name)) {
                        continue;
                    }
                }

                missing_type_hints::check_constant_type_hint(context, class_like_constant);

                class_like_constant.analyze(context, &mut block_context, artifacts)?;
            }
            ClassLikeMember::Property(property) => {
                if context.settings.diff {
                    let first_var_name = match property {
                        Property::Plain(plain) => plain.items.first().map(|item| word(item.variable().name)),
                        Property::Hooked(hooked) => Some(word(hooked.item.variable().name)),
                    };

                    if let Some(var_name) = first_var_name
                        && context.codebase.safe_symbol_members.contains(&(class_like_metadata.name, var_name))
                    {
                        continue;
                    }
                }

                missing_type_hints::check_property_type_hint(context, class_like_metadata, property);

                // Check for imprecise type hints (bare `array` or `iterable`)
                let first_property_name = match property {
                    Property::Plain(plain) => plain.items.first().map(|item| word(item.variable().name)),
                    Property::Hooked(hooked) => Some(word(hooked.item.variable().name)),
                };

                let prop_meta = first_property_name.and_then(|name| class_like_metadata.properties.get(&name));
                missing_type_hints::check_imprecise_property_type_hint(context, property, prop_meta);

                let property_names: Vec<Word> = match property {
                    Property::Plain(plain) => plain.items.iter().map(|item| word(item.variable().name)).collect(),
                    Property::Hooked(hooked) => {
                        vec![word(hooked.item.variable().name)]
                    }
                };

                for property_name in property_names {
                    if let Some(prop_meta) = class_like_metadata.properties.get(&property_name)
                        && let Some(type_meta) = &prop_meta.type_metadata
                    {
                        check_type_metadata(context, type_meta);

                        if type_meta.from_docblock
                            && let Some(type_decl_meta) = &prop_meta.type_declaration_metadata
                        {
                            check_type_metadata(context, type_decl_meta);
                        }
                    }
                }

                property.analyze(context, &mut block_context, artifacts)?;
            }
            ClassLikeMember::EnumCase(enum_case) => {
                if context.settings.diff {
                    let case_name = word(enum_case.item.name().value);
                    if context.codebase.safe_symbol_members.contains(&(class_like_metadata.name, case_name)) {
                        continue;
                    }
                }

                enum_case.analyze(context, &mut block_context, artifacts)?;
            }
            ClassLikeMember::Method(method) => {
                method.analyze(context, &mut block_context, artifacts)?;
            }
            _ => {}
        }
    }

    // Check trait constant overrides AFTER constants have been analyzed
    // so we can compare their inferred values
    check_class_like_constants(context, class_like_metadata, members);
    check_ambiguous_inherited_constants(context, class_like_metadata, extends_ast, implements_ast, members);
    constant::check_self_referencing_constants(context, class_like_metadata, members);

    if has_complete_hierarchy {
        crate::readonly::finalize_class_writes(context, artifacts, class_like_metadata);
        initialization::check_property_initialization(
            context,
            artifacts,
            class_like_metadata,
            declaration_span,
            name_span,
        )?;
    }

    Ok(())
}

#[allow(clippy::unwrap_used)]
fn check_class_like_extends<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    extends_ast: Option<&Extends<'arena>>,
) where
    A: Arena,
{
    // This check only applies to classes and interfaces, which can use `extends`.
    if !class_like_metadata.kind.is_class() && !class_like_metadata.kind.is_interface() {
        return;
    }

    let Some(extends) = extends_ast else {
        return;
    };

    let using_kind_str = class_like_metadata.kind.as_str();
    let using_kind_capitalized =
        format!("{}{}", using_kind_str.chars().next().unwrap().to_uppercase(), &using_kind_str[1..]);
    let using_name = class_like_metadata.original_name;
    let using_class_span = class_like_metadata.name_span.unwrap_or(class_like_metadata.span);

    let extends_itself = extends.types.iter().any(|extended_type| {
        context.resolved_names.get(&extended_type).eq_ignore_ascii_case(class_like_metadata.name.as_bytes())
    });

    if !extends_itself
        && (class_like_metadata.all_parent_classes.contains(&class_like_metadata.name)
            || class_like_metadata.all_parent_interfaces.contains(&class_like_metadata.name))
    {
        context.collector.report_with_code(
            IssueCode::InvalidExtend,
            Issue::error(format!("{using_kind_capitalized} `{using_name}` extends itself through its parents."))
                .with_annotation(Annotation::primary(using_class_span).with_message("This inheritance forms a cycle"))
                .with_note("PHP cannot declare a type that is its own ancestor."),
        );
    }

    let mut seen = HashSet::default();
    for extended_type in &extends.types {
        let extended_type_str = context.resolved_names.get(&extended_type);
        if !seen.insert(extended_type_str.to_ascii_lowercase()) {
            context.collector.report_with_code(
                IssueCode::InvalidExtend,
                Issue::error(format!(
                    "{using_kind_capitalized} `{using_name}` extends `{}` more than once.",
                    BytesDisplay(extended_type_str)
                ))
                .with_annotation(Annotation::primary(extended_type.span()).with_message("Listed again here")),
            );

            continue;
        }

        let extended_class_metadata = context.codebase.get_class_like(extended_type_str);

        // Case: The extended type does not exist.
        let Some(extended_class_metadata) = extended_class_metadata else {
            let extended_name = BytesDisplay(extended_type_str);

            context.collector.report_with_code(
                IssueCode::NonExistentClassLike,
                Issue::error(format!("{using_kind_capitalized} `{using_name}` cannot extend unknown type `{extended_name}`"))
                    .with_annotation(Annotation::primary(extended_type.span()).with_message("This type could not be found"))
                    .with_note("Mago could not find a definition for this class, interface, or trait.")
                    .with_help("Ensure the name is correct, including its namespace, and that it is properly defined and autoloadable."),
            );
            continue;
        };

        let extended_name = extended_class_metadata.original_name;
        let extended_kind_str = extended_class_metadata.kind.as_str();
        let extended_kind_prefix =
            if extended_class_metadata.kind.is_class() || extended_class_metadata.kind.is_trait() { "a" } else { "an" };
        let extended_class_span = extended_class_metadata.name_span.unwrap_or(extended_class_metadata.span);

        if extended_class_metadata.flags.is_deprecated() && !class_like_metadata.flags.is_deprecated() {
            context.collector.report_with_code(
                IssueCode::DeprecatedClass,
                Issue::warning(format!("Use of deprecated class `{extended_name}` in `extends` clause"))
                    .with_annotation(Annotation::primary(extended_type.span()).with_message("This class is marked as deprecated"))
                    .with_annotation(Annotation::secondary(extended_class_span).with_message(format!("`{extended_name}` was marked deprecated here")))
                    .with_note("The parent type is deprecated and may be removed in a future version, which would break this child type.")
                    .with_help("Consider refactoring to avoid extending this type, or consult its documentation for alternatives."),
            );
        }

        if context.settings.check_experimental
            && extended_class_metadata.flags.is_experimental()
            && !class_like_metadata.flags.is_experimental()
        {
            context.collector.report_with_code(
                IssueCode::ExperimentalUsage,
                Issue::warning(format!("Usage of experimental class-like `{extended_name}`."))
                    .with_annotation(
                        Annotation::primary(extended_type.span())
                            .with_message(format!("`{extended_name}` is marked as `@experimental`.")),
                    )
                    .with_note("Experimental APIs may change or be removed without notice.")
                    .with_help("Mark the current class as `@experimental` to suppress this warning."),
            );
        }

        if class_like_metadata.kind.is_interface() {
            if !extended_class_metadata.kind.is_interface() {
                context.collector.report_with_code(
                    IssueCode::InvalidExtend,
                    Issue::error(format!("Interface `{using_name}` cannot extend non-interface type `{extended_name}`"))
                        .with_annotation(Annotation::primary(extended_type.span())
                            .with_message(format!("...because it is {extended_kind_prefix} {extended_kind_str}, not an interface")))
                        .with_annotation(Annotation::secondary(extended_class_span)
                            .with_message(format!("`{extended_name}` is defined as {extended_kind_prefix} {extended_kind_str} here")))
                        .with_note("In PHP, an interface can only extend other interfaces.")
                        .with_help(format!("To resolve this, change `{extended_name}` to be an interface, or change `{using_name}` to a class if you intended to extend a class.")),
                );

                continue;
            }

            if extended_class_metadata.flags.is_enum_interface() && !class_like_metadata.flags.is_enum_interface() {
                context.collector.report_with_code(
                    IssueCode::InvalidExtend,
                    Issue::error(format!("Interface `{using_name}` cannot extend enum-interface `{extended_name}`"))
                        .with_annotation(Annotation::primary(using_class_span).with_message("This interface is not an `@enum-interface`..."))
                        .with_annotation(Annotation::secondary(extended_type.span()).with_message("...but it extends an `@enum-interface`"))
                        .with_note("An interface marked with `@enum-interface` can only be extended by other interfaces that are also marked with `@enum-interface`.")
                        .with_help(format!("To resolve this, add the `@enum-interface` PHPDoc tag to `{using_name}`, or extend a regular, non-enum interface.")),
                );
            }
        }

        if class_like_metadata.kind.is_class() {
            if !extended_class_metadata.kind.is_class() {
                context.collector.report_with_code(
                    IssueCode::InvalidExtend,
                    Issue::error(format!("Class `{using_name}` cannot extend non-class type `{extended_name}`"))
                        .with_annotation(Annotation::primary(extended_type.span()).with_message(format!(
                            "...because it is {extended_kind_prefix} {extended_kind_str}, not a class"
                        )))
                        .with_annotation(Annotation::secondary(extended_class_span).with_message(format!(
                            "`{extended_name}` is defined as {extended_kind_prefix} {extended_kind_str} here"
                        )))
                        .with_note("In PHP, a class can only extend another class.")
                        .with_help("To inherit from an interface, use `implements`. To use a trait, use `use`."),
                );

                continue;
            }

            if extended_class_metadata.flags.is_final() {
                context.collector.report_with_code(
                    IssueCode::ExtendFinalClass,
                    Issue::error(format!("Class `{using_name}` cannot extend final class `{extended_name}`"))
                        .with_annotation(Annotation::primary(extended_type.span()).with_message("This inheritance is not allowed"))
                        .with_annotation(Annotation::secondary(extended_class_span).with_message(format!("`{extended_name}` is declared 'final' here")))
                        .with_note("A class marked as `final` cannot be extended by any other class.")
                        .with_help(format!("To resolve this, either remove the `final` keyword from `{extended_name}`, or choose a different class to extend.")),
                );
            }

            if extended_class_metadata.flags.is_readonly() && !class_like_metadata.flags.is_readonly() {
                context.collector.report_with_code(
                    IssueCode::InvalidExtend,
                    Issue::error(format!("Non-readonly class `{using_name}` cannot extend readonly class `{extended_name}`"))
                        .with_annotation(Annotation::primary(using_class_span).with_message("This class is not `readonly`..."))
                        .with_annotation(Annotation::secondary(extended_class_span).with_message(format!("...but it extends `{extended_name}`, which is `readonly`")))
                        .with_note("A `readonly` class can only be extended by another `readonly` class.")
                        .with_help(format!("To resolve this, either make the `{using_name}` class `readonly`, or extend a different, non-readonly class.")),
                );
            } else if !extended_class_metadata.flags.is_readonly() && class_like_metadata.flags.is_readonly() {
                context.collector.report_with_code(
                    IssueCode::InvalidExtend,
                    Issue::error(format!("Readonly class `{using_name}` cannot extend non-readonly class `{extended_name}`"))
                        .with_annotation(Annotation::primary(using_class_span).with_message("This class is `readonly`..."))
                        .with_annotation(Annotation::secondary(extended_class_span).with_message(format!("...but it extends `{extended_name}`, which is not `readonly`")))
                        .with_note("A non-`readonly` class can only be extended by another non-`readonly` class.")
                        .with_help(format!("To resolve this, either make the `{using_name}` class non-`readonly`, or extend a different, readonly class.")),
                );
            }

            if let Some(required_interface) =
                class_like_metadata.get_missing_required_interface(extended_class_metadata)
            {
                let required_interface = context
                    .codebase
                    .get_class_like_by_name(*required_interface)
                    .map_or(*required_interface, |metadata| metadata.original_name);

                context.collector.report_with_code(
                    IssueCode::MissingRequiredInterface,
                    Issue::error(format!("Class `{using_name}` must implement required interface `{required_interface}`"))
                        .with_annotation(Annotation::primary(using_class_span).with_message(format!("...because its parent `{extended_name}` requires it")))
                        .with_annotation(Annotation::secondary(extended_class_span).with_message("Requirement declared here (likely via `@require-implements`)"))
                        .with_note("When a class uses `@require-implements`, all of its concrete child classes must implement the specified interface.")
                        .with_help(format!("Add `implements {required_interface}` to the `{using_name}` definition, or declare `{using_name}` as `abstract`.")),
                );
            }

            if !class_like_metadata.is_permitted_to_inherit(extended_class_metadata) {
                context.collector.report_with_code(
                    IssueCode::InvalidExtend,
                    Issue::error(format!("Class `{using_name}` is not permitted to extend `{extended_name}`"))
                        .with_annotation(Annotation::primary(extended_type.span()).with_message("This inheritance is restricted"))
                        .with_annotation(Annotation::secondary(extended_class_span)
                            .with_message(format!("The `@inheritors` annotation on this class does not include `{using_name}`")))
                        .with_note("The `@inheritors` annotation on a class or interface restricts which types are allowed to extend it.")
                        .with_help(format!("To allow this, add `{using_name}` to the list in the `@inheritors` PHPDoc tag for `{extended_name}`.")),
                );
            }
        }

        let actual_parameters_count =
            class_like_metadata.template_type_extends_count.get(&extended_class_metadata.name).copied().unwrap_or(0);

        check_template_parameters(
            context,
            class_like_metadata,
            extended_class_metadata,
            actual_parameters_count,
            InheritanceKind::Extends(extended_type.span()),
        );
    }
}

#[allow(clippy::unwrap_used)]
fn check_class_like_implements<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    implements_ast: Option<&Implements<'arena>>,
    checked_signatures: &mut HashSet<(Word, Word)>,
) where
    A: Arena,
{
    // This check only applies to classes and enums, which can use `implements`.
    if !class_like_metadata.kind.is_class() && !class_like_metadata.kind.is_enum() {
        // A separate check in the semantic analyzer will catch `implements` on an invalid type like a trait or interface.
        return;
    }

    let Some(implements) = implements_ast else {
        return;
    };

    let using_kind_str = class_like_metadata.kind.as_str();
    let using_kind_capitalized =
        format!("{}{}", using_kind_str.chars().next().unwrap().to_uppercase(), &using_kind_str[1..]);
    let using_name = class_like_metadata.original_name;
    let using_class_span = class_like_metadata.name_span.unwrap_or(class_like_metadata.span);

    let mut seen = HashSet::default();
    let mut reported_required_parents = HashSet::default();
    for implemented_type in &implements.types {
        let implemented_type_str = context.resolved_names.get(&implemented_type);
        if !seen.insert(implemented_type_str.to_ascii_lowercase()) {
            context.collector.report_with_code(
                IssueCode::InvalidImplement,
                Issue::error(format!(
                    "{using_kind_capitalized} `{using_name}` implements `{}` more than once.",
                    BytesDisplay(implemented_type_str)
                ))
                .with_annotation(Annotation::primary(implemented_type.span()).with_message("Listed again here")),
            );

            continue;
        }

        let implemented_interface_metadata = context.codebase.get_class_like(implemented_type_str);

        if let Some(implemented_metadata) = implemented_interface_metadata {
            let implemented_name = implemented_metadata.original_name;
            let implemented_kind_str = implemented_metadata.kind.as_str();
            let implemented_class_span = implemented_metadata.name_span.unwrap_or(implemented_metadata.span);
            let implemented_kind_prefix =
                if implemented_metadata.kind.is_class() || implemented_metadata.kind.is_trait() { "a" } else { "an" };

            if !implemented_metadata.kind.is_interface() {
                context.collector.report_with_code(
                    IssueCode::InvalidImplement,
                    Issue::error(format!("{using_kind_capitalized} `{using_name}` cannot implement non-interface type `{implemented_name}`"))
                        .with_annotation(Annotation::primary(implemented_type.span())
                            .with_message(format!("...because it is {implemented_kind_prefix} {implemented_kind_str}, not an interface")))
                        .with_annotation(Annotation::secondary(implemented_class_span)
                            .with_message(format!("`{implemented_name}` is defined as {implemented_kind_prefix} {implemented_kind_str} here")))
                        .with_note("The `implements` keyword is exclusively for implementing interfaces.")
                        .with_help("To inherit from a class, use `extends`. To use a trait, use `use`."),
                );

                continue;
            }

            if context.settings.check_experimental
                && implemented_metadata.flags.is_experimental()
                && !class_like_metadata.flags.is_experimental()
            {
                context.collector.report_with_code(
                    IssueCode::ExperimentalUsage,
                    Issue::warning(format!("Usage of experimental interface `{implemented_name}`."))
                        .with_annotation(
                            Annotation::primary(implemented_type.span())
                                .with_message(format!("`{implemented_name}` is marked as `@experimental`.")),
                        )
                        .with_note("Experimental APIs may change or be removed without notice.")
                        .with_help("Mark the current class as `@experimental` to suppress this warning."),
                );
            }

            if implemented_metadata.flags.is_enum_interface() && !class_like_metadata.kind.is_enum() {
                context.collector.report_with_code(
                    IssueCode::InvalidImplement,
                    Issue::error(format!("{using_kind_capitalized} `{using_name}` cannot implement enum-only interface `{implemented_name}`"))
                        .with_annotation(Annotation::primary(using_class_span).with_message(format!("This {using_kind_str} is not an enum...")))
                        .with_annotation(Annotation::secondary(implemented_type.span()).with_message("...but it implements an interface restricted to enums"))
                        .with_annotation(Annotation::secondary(implemented_class_span).with_message("This interface is marked with `@enum-interface` here"))
                        .with_note("An interface marked with `@enum-interface` can only be implemented by enums.")
                        .with_help(format!("To resolve this, either change `{using_name}` to be an enum, or implement a different, non-enum interface.")),
                );
            }

            if !class_like_metadata.is_permitted_to_inherit(implemented_metadata) {
                context.collector.report_with_code(
                    IssueCode::InvalidImplement,
                    Issue::error(format!("{using_kind_capitalized} `{using_name}` is not permitted to implement `{implemented_name}`"))
                         .with_annotation(Annotation::primary(implemented_type.span()).with_message("This implementation is restricted"))
                        .with_annotation(Annotation::secondary(implemented_class_span)
                            .with_message(format!("The `@inheritors` annotation on this interface does not include `{using_name}`")))
                        .with_note("The `@inheritors` annotation on an interface restricts which types are allowed to implement it.")
                        .with_help(format!("To allow this, add `{using_name}` to the list in the `@inheritors` PHPDoc tag for `{implemented_name}`.")),
                );
            }

            for requiring_metadata in std::iter::once(implemented_metadata).chain(
                implemented_metadata
                    .all_parent_interfaces
                    .iter()
                    .filter_map(|interface| context.codebase.get_class_like_by_name(*interface)),
            ) {
                let Some(required_class) = class_like_metadata.get_missing_required_extends(requiring_metadata) else {
                    continue;
                };

                if !reported_required_parents.insert(*required_class) {
                    continue;
                }

                let required_class = context
                    .codebase
                    .get_class_like_by_name(*required_class)
                    .map_or(*required_class, |metadata| metadata.original_name);
                let requiring_name = requiring_metadata.original_name;

                context.collector.report_with_code(
                    IssueCode::MissingRequiredParent,
                    Issue::error(format!("{using_kind_capitalized} `{using_name}` must extend required class `{required_class}`"))
                        .with_annotation(Annotation::primary(using_class_span).with_message(format!("...because the interface `{requiring_name}` requires it")))
                        .with_annotation(Annotation::secondary(implemented_type.span()).with_message(format!("The requirement is introduced by implementing `{implemented_name}` here")))
                        .with_note("When an interface uses `@require-extends`, every class implementing it must extend the specified class.")
                        .with_help(format!("Add `extends {required_class}` to the `{using_name}` definition, or ensure it is a parent class.")),
                );
            }

            let actual_parameters_count = class_like_metadata
                .template_type_implements_count
                .get(&implemented_metadata.name)
                .copied()
                .unwrap_or(0);

            check_template_parameters(
                context,
                class_like_metadata,
                implemented_metadata,
                actual_parameters_count,
                InheritanceKind::Implements(implemented_type.span()),
            );

            check_interface_method_signatures(context, class_like_metadata, implemented_metadata, checked_signatures);
        } else {
            let implemented_type_str = context.resolved_names.get(&implemented_type);
            let implemented_name = BytesDisplay(implemented_type_str);

            context.collector.report_with_code(
                IssueCode::NonExistentClassLike,
                Issue::error(format!("{using_kind_capitalized} `{using_name}` cannot implement unknown type `{implemented_name}`"))
                    .with_annotation(Annotation::primary(implemented_type.span()).with_message("This type could not be found"))
                    .with_note("Mago could not find a definition for this interface. The `implements` keyword is for interfaces only.")
                    .with_help("Ensure the name is correct, including its namespace, and that it is properly defined and autoloadable."),
            );
        }
    }
}

#[allow(clippy::unwrap_used)]
fn check_class_like_use<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    trait_use: &TraitUse<'arena>,
) where
    A: Arena,
{
    let using_kind_str = class_like_metadata.kind.as_str();
    let using_kind_capitalized =
        format!("{}{}", using_kind_str.chars().next().unwrap().to_uppercase(), &using_kind_str[1..]);
    let using_name = class_like_metadata.original_name;
    let using_class_span = class_like_metadata.name_span.unwrap_or(class_like_metadata.span);

    for used_type in &trait_use.trait_names {
        let used_type_str = context.resolved_names.get(&used_type);
        let used_trait_metadata = context.codebase.get_class_like(used_type_str);

        let Some(used_trait_metadata) = used_trait_metadata else {
            let used_name = BytesDisplay(used_type_str);

            context.collector.report_with_code(
                IssueCode::NonExistentClassLike,
                Issue::error(format!("{using_kind_capitalized} `{using_name}` cannot use unknown type `{used_name}`"))
                    .with_annotation(Annotation::primary(used_type.span()).with_message("This type could not be found"))
                    .with_note("Mago could not find a definition for this trait. The `use` keyword is for traits only.")
                    .with_help("Ensure the name is correct, including its namespace, and that it is properly defined and autoloadable."),
            );

            continue;
        };

        let used_name = used_trait_metadata.original_name;
        let used_kind_str = used_trait_metadata.kind.as_str();
        let used_kind_prefix =
            if used_trait_metadata.kind.is_class() || used_trait_metadata.kind.is_trait() { "a" } else { "an" };
        let used_class_span = used_trait_metadata.name_span.unwrap_or(used_trait_metadata.span);

        // Case: Using something that is not a trait.
        if !used_trait_metadata.kind.is_trait() {
            context.collector.report_with_code(
                IssueCode::InvalidTraitUse,
                Issue::error(format!(
                    "{using_kind_capitalized} `{using_name}` cannot use non-trait type `{used_name}`"
                ))
                .with_annotation(
                    Annotation::primary(used_type.span())
                        .with_message(format!("...because it is {used_kind_prefix} {used_kind_str}, not a trait")),
                )
                .with_annotation(
                    Annotation::secondary(used_class_span)
                        .with_message(format!("`{used_name}` is defined as {used_kind_prefix} {used_kind_str} here")),
                )
                .with_note("The `use` keyword is exclusively for including traits in classes, enums, or other traits.")
                .with_help("To inherit from a class, use `extends`. To implement an interface, use `implements`."),
            );

            continue;
        }

        if context.settings.check_experimental
            && used_trait_metadata.flags.is_experimental()
            && !class_like_metadata.flags.is_experimental()
        {
            context.collector.report_with_code(
                IssueCode::ExperimentalUsage,
                Issue::warning(format!("Usage of experimental trait `{used_name}`."))
                    .with_annotation(
                        Annotation::primary(used_type.span())
                            .with_message(format!("`{used_name}` is marked as `@experimental`.")),
                    )
                    .with_note("Experimental APIs may change or be removed without notice.")
                    .with_help("Mark the current class as `@experimental` to suppress this warning."),
            );
        }

        if used_trait_metadata.flags.is_deprecated() && !class_like_metadata.flags.is_deprecated() {
            context.collector.report_with_code(
                IssueCode::DeprecatedTrait,
                Issue::error(format!("Use of deprecated trait `{used_name}` in `{using_name}`"))
                    .with_annotation(Annotation::primary(used_type.span()).with_message("This trait is marked as deprecated"))
                    .with_annotation(Annotation::secondary(used_class_span).with_message(format!("`{used_name}` was marked as deprecated here")))
                    .with_note("This trait is deprecated and may be removed in a future version, which would break the consuming type.")
                    .with_help("Consider refactoring to avoid using this trait, or consult its documentation for alternatives."),
            );
        }

        if let Some(required_interface) = class_like_metadata.get_missing_required_interface(used_trait_metadata) {
            let required_interface = context
                .codebase
                .get_class_like_by_name(*required_interface)
                .map_or(*required_interface, |metadata| metadata.original_name);

            context.collector.report_with_code(
                IssueCode::MissingRequiredInterface,
                Issue::error(format!("{using_kind_capitalized} `{using_name}` must implement required interface `{required_interface}`"))
                    .with_annotation(Annotation::primary(using_class_span).with_message(format!("...because the trait `{used_name}` requires it")))
                    .with_annotation(Annotation::secondary(used_type.span()).with_message(format!("The requirement is introduced by using `{used_name}` here")))
                    .with_note("When a trait uses `@require-implements`, any concrete class using that trait must implement the specified interface.")
                    .with_help(format!("Add `implements {required_interface}` to the `{using_name}` definition, or declare it as `abstract`.")),
            );
        }

        if let Some(required_class) = class_like_metadata.get_missing_required_extends(used_trait_metadata) {
            let required_class = context
                .codebase
                .get_class_like_by_name(*required_class)
                .map_or(*required_class, |metadata| metadata.original_name);

            context.collector.report_with_code(
                IssueCode::MissingRequiredParent,
                Issue::error(format!(
                    "{using_kind_capitalized} `{using_name}` must extend required class `{required_class}`"
                ))
                .with_annotation(
                    Annotation::primary(using_class_span)
                        .with_message(format!("...because the trait `{used_name}` requires it")),
                )
                .with_annotation(
                    Annotation::secondary(used_type.span())
                        .with_message(format!("The requirement is introduced by using `{used_name}` here")),
                )
                .with_note(
                    "When a trait uses `@require-extends`, any class using that trait must extend the specified class.",
                )
                .with_help(format!(
                    "Add `extends {required_class}` to the `{using_name}` definition, or ensure it is a parent class."
                )),
            );
        }

        if !class_like_metadata.is_permitted_to_inherit(used_trait_metadata) {
            context.collector.report_with_code(
                IssueCode::InvalidTraitUse,
                Issue::error(format!(
                    "{using_kind_capitalized} `{using_name}` is not permitted to use trait `{used_name}`"
                ))
                .with_annotation(Annotation::primary(used_type.span()).with_message("This usage is restricted"))
                .with_annotation(Annotation::secondary(used_class_span).with_message(format!(
                    "The `@inheritors` annotation on this trait does not include `{using_name}`"
                )))
                .with_note("The `@inheritors` annotation on a trait restricts which types are allowed to use it.")
                .with_help(format!(
                    "To allow this, add `{using_name}` to the list in the `@inheritors` PHPDoc tag for `{used_name}`."
                )),
            );
        }

        check_template_parameters(
            context,
            class_like_metadata,
            used_trait_metadata,
            class_like_metadata.template_type_uses_count.get(&used_trait_metadata.name).copied().unwrap_or(0),
            InheritanceKind::Use(used_type.span()),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InheritanceKind {
    Extends(Span),
    Implements(Span),
    Use(Span),
}

impl HasSpan for InheritanceKind {
    fn span(&self) -> Span {
        match self {
            InheritanceKind::Extends(span) => *span,
            InheritanceKind::Implements(span) => *span,
            InheritanceKind::Use(span) => *span,
        }
    }
}

fn check_template_parameters<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    parent_metadata: &'ctx ClassLikeMetadata,
    actual_parameters_count: usize,
    inheritance: InheritanceKind,
) where
    A: Arena,
{
    let expected_parameters_count = parent_metadata.template_types.len();
    let min_required_parameters_count =
        parent_metadata.template_types.values().take_while(|t| t.default.is_none()).count();

    let class_name = class_like_metadata.original_name;
    let class_kind_str = class_like_metadata.kind.as_str();
    let parent_name = parent_metadata.original_name;
    let class_name_span = class_like_metadata.name_span.unwrap_or(class_like_metadata.span);
    let parent_definition_span = parent_metadata.name_span.unwrap_or(parent_metadata.span);
    let primary_annotation_span = inheritance.span();
    let (inheritance_keyword, inheritance_tag) = match inheritance {
        InheritanceKind::Extends(_) => ("extends", "@extends"),
        InheritanceKind::Implements(_) => ("implements", "@implements"),
        InheritanceKind::Use(_) => ("uses", "@use"),
    };

    if min_required_parameters_count > actual_parameters_count {
        let issue = Issue::error(format!(
            "Too few template arguments for `{parent_name}`: expected at least {min_required_parameters_count}, but found {actual_parameters_count}."
        ))
        .with_annotation(
            Annotation::primary(primary_annotation_span)
                .with_message(format!("Too few template arguments provided here when `{class_name}` {inheritance_keyword} `{parent_name}`")),
        )
        .with_annotation(
            Annotation::secondary(class_name_span)
                .with_message(format!("Declaration of `{class_name}` is here")),
        )
        .with_annotation(
            Annotation::secondary(parent_definition_span)
                .with_message(format!("`{parent_name}` is defined with {expected_parameters_count} template parameters")),
        )
        .with_help(format!("Provide all {expected_parameters_count} required template arguments in the `{inheritance_tag}` docblock tag for `{class_name}`."));

        context.collector.report_with_code(IssueCode::MissingTemplateParameter, issue);
    } else if expected_parameters_count < actual_parameters_count {
        let issue = Issue::error(format!(
            "Too many template arguments for `{parent_name}`: expected {expected_parameters_count}, but found {actual_parameters_count}."
        ))
        .with_annotation(
            Annotation::primary(primary_annotation_span)
                .with_message(format!("Too many template arguments provided here when `{class_name}` {inheritance_keyword} `{parent_name}`")),
        )
        .with_annotation(
            Annotation::secondary(class_name_span)
                .with_message(format!("Declaration of `{class_name}` is here")),
        )
        .with_annotation(
            Annotation::secondary(parent_definition_span)
                .with_message(format!("`{parent_name}` is defined with {expected_parameters_count} template parameters")),
        )
        .with_help(format!("Remove the extra arguments from the `{inheritance_tag}` tag for `{class_name}`."));

        context.collector.report_with_code(IssueCode::ExcessTemplateParameter, issue);
    }

    let own_template_parameters_len = class_like_metadata.template_types.len();
    if parent_metadata.flags.has_consistent_templates() && own_template_parameters_len != expected_parameters_count {
        context.collector.report_with_code(
            IssueCode::InconsistentTemplate,
            Issue::error(format!(
                "Template parameter count mismatch: `{class_name}` must have {expected_parameters_count} template parameters to match `{parent_name}`."
            ))
            .with_annotation(Annotation::primary(class_name_span).with_message(format!("This {class_kind_str} defines {own_template_parameters_len} template parameters...")))
            .with_annotation(Annotation::secondary(parent_definition_span).with_message(format!("...but parent `{parent_name}` is marked `@consistent-templates` and expects {expected_parameters_count}.")))
            .with_help(format!("Ensure the number of template parameters on this {class_kind_str} matches its parent.")),
        );
    }

    if expected_parameters_count > 0
        && let Some(extended_parameters) = class_like_metadata.template_extended_parameters.get(&parent_metadata.name)
    {
        let mut i = 0;
        let mut previous_extended_types: IndexMap<Word, Vec<GenericTemplate>, RandomState> = IndexMap::default();

        for (template_name, _) in &parent_metadata.template_types {
            if let Some(extended_type) = extended_parameters.get(template_name) {
                previous_extended_types
                    .entry(*template_name)
                    .or_default()
                    .push(GenericTemplate::new(GenericParent::ClassLike(parent_metadata.name), extended_type.clone()));
            }
        }

        for (template_name, parent_template) in &parent_metadata.template_types {
            let Some(mut extended_type) = extended_parameters.get(template_name).cloned() else {
                i += 1;
                continue;
            };

            check_template_arguments(context, TypeRef::Union(&extended_type), inheritance.span());

            let mut template_type = parent_template.constraint.clone();

            expand_union(
                context.codebase,
                &mut extended_type,
                &TypeExpansionOptions { self_class: Some(class_like_metadata.original_name), ..Default::default() },
            );

            expand_union(
                context.codebase,
                &mut template_type,
                &TypeExpansionOptions { self_class: Some(class_like_metadata.original_name), ..Default::default() },
            );

            let extended_type_str = extended_type.get_id();

            if parent_metadata
                .template_variance
                .get(i)
                .is_some_and(mago_codex::ttype::template::variance::Variance::is_invariant)
            {
                for extended_type_atomic in extended_type.types.as_ref() {
                    let TAtomic::GenericParameter(generic_parameter) = extended_type_atomic else {
                        continue;
                    };

                    let Some(local_offset) = class_like_metadata
                        .template_types
                        .iter()
                        .position(|(name, _)| *name == generic_parameter.parameter_name)
                    else {
                        continue;
                    };

                    if class_like_metadata
                        .template_variance
                        .get(local_offset)
                        .is_some_and(mago_codex::ttype::template::variance::Variance::is_covariant)
                    {
                        let child_template_name = generic_parameter.parameter_name;

                        context.collector.report_with_code(
                            IssueCode::InvalidTemplateParameter,
                            Issue::error("Invalid template variance: cannot use a covariant template to satisfy an invariant one.")
                                .with_annotation(Annotation::primary(class_name_span).with_message(format!("In the definition of `{class_name}`")))
                                .with_note(format!("The parent `{parent_name}` defines template `{template_name}` as invariant (`@template`)."))
                                .with_note(format!("But it is being satisfied by the covariant template `{child_template_name}` (`@template-covariant`) from `{class_name}`."))
                                .with_help("Make the child template parameter invariant as well (`@template`), or change the parent's variance if appropriate."),
                        );
                    }
                }
            }

            check_extended_template_variance(
                context,
                class_like_metadata,
                parent_metadata,
                i,
                &extended_type,
                class_name_span,
            );

            if parent_metadata.flags.has_consistent_templates() {
                for extended_type_atomic in extended_type.types.as_ref() {
                    let extended_as_template = extended_type_atomic.get_generic_parameter_name();
                    if extended_as_template.is_none() {
                        context.collector.report_with_code(
                            IssueCode::InvalidTemplateParameter,
                            Issue::error("Inconsistent template: expected a template parameter, but found a concrete type.")
                                .with_annotation(Annotation::primary(parent_definition_span).with_message(format!(
                                    "Expected a template parameter, but got `{}`",
                                    extended_type.get_id(),
                                )))
                                .with_note(format!("Because `{parent_name}` is marked `@consistent-templates`, its template parameters must be extended with other template parameters, not concrete types."))
                                .with_help(format!("Change this to a template parameter defined on `{class_name}`.")),
                        );
                    } else if let Some(child_template_name) = extended_as_template
                        && let Some(child_template) = class_like_metadata.get_template_type(child_template_name)
                        && let child_template_type = &child_template.constraint
                        && child_template_type.get_id() != template_type.get_id()
                    {
                        context.collector.report_with_code(
                            IssueCode::InvalidTemplateParameter,
                            Issue::error("Inconsistent template: template parameter constraints do not match.")
                                .with_annotation(Annotation::primary(class_name_span).with_message(format!("This template parameter has constraint `{}`...", child_template_type.get_id())))
                                .with_annotation(Annotation::secondary(parent_definition_span).with_message(format!("...but parent `{parent_name}` requires a constraint of `{}` for this template.", template_type.get_id())))
                                .with_note(format!("Because `{parent_name}` is marked `@consistent-templates`, the constraints of its template parameters must be identical in child classes."))
                                .with_help("Adjust the constraint on the child template parameter to match the parent's."),
                        );
                    }
                }
            }

            if template_type.is_mixed() {
                previous_extended_types
                    .entry(*template_name)
                    .or_default()
                    .push(GenericTemplate::new(GenericParent::ClassLike(parent_metadata.name), extended_type));
            } else {
                let mut template_result = TemplateResult::new(previous_extended_types.clone(), HashMap::default());
                let mut replaced_template_type = definition_type_replacer::replace(
                    &template_type,
                    &mut template_result,
                    context.codebase,
                    DefinitionReplacementOptions {
                        calling_class: Some(class_like_metadata.name),
                        ..Default::default()
                    },
                );

                expand_union(
                    context.codebase,
                    &mut replaced_template_type,
                    &TypeExpansionOptions {
                        self_class: Some(class_like_metadata.original_name),
                        static_class_type: StaticClassType::Name(class_like_metadata.name),
                        ..Default::default()
                    },
                );

                if is_type_compatible(context.codebase, &extended_type, &replaced_template_type) {
                    previous_extended_types
                        .entry(*template_name)
                        .or_default()
                        .push(GenericTemplate::new(GenericParent::ClassLike(parent_metadata.name), extended_type));
                } else {
                    let replaced_type_str = replaced_template_type.get_id();

                    context.collector.report_with_code(
                        IssueCode::InvalidTemplateParameter,
                        Issue::error(format!(
                            "Template argument for `{parent_name}` is not compatible with its constraint."
                        ))
                        .with_annotation(
                            Annotation::primary(class_name_span)
                                .with_message(format!("In the definition of `{class_name}`")),
                        )
                        .with_note(format!("The type `{extended_type_str}` provided for template `{template_name}`..."))
                        .with_note(format!(
                            "...does not satisfy the required constraint of `{replaced_type_str}` from `{parent_name}`."
                        ))
                        .with_help("Change the provided type to be compatible with the template constraint."),
                    );
                }
            }

            i += 1;
        }
    }
}

/// Checks if this is the same method that was inherited (not overridden).
/// Example: `StringBox` extends Box and inherits `Box::setValue` without overriding it.
#[inline]
fn should_skip_same_method(appearing_fqcn: &[u8], overridden_fqcn: &[u8]) -> bool {
    appearing_fqcn.eq_ignore_ascii_case(overridden_fqcn)
}

/// Checks if this is a trait-to-trait abstract method conflict that should be handled
/// by `check_trait_method_conflicts` instead of here.
///
/// We skip when BOTH methods are:
/// - From different traits
/// - Both are abstract
/// - Both traits are used by the current class
#[inline]
fn should_skip_trait_to_trait_conflict(
    appearing_class: &ClassLikeMetadata,
    appearing_method: &FunctionLikeMetadata,
    overridden_class: &ClassLikeMetadata,
    overridden_method: &FunctionLikeMetadata,
    class_like_metadata: &ClassLikeMetadata,
) -> bool {
    if !appearing_class.kind.is_trait() || !overridden_class.kind.is_trait() {
        return false;
    }

    let appearing_is_abstract = appearing_method.method_metadata.as_ref().is_some_and(|m| m.is_abstract);
    let overridden_is_abstract = overridden_method.method_metadata.as_ref().is_some_and(|m| m.is_abstract);

    if !appearing_is_abstract || !overridden_is_abstract {
        return false;
    }

    let appearing_lowercase = ascii_lowercase_word(appearing_class.name.as_bytes());
    let overridden_lowercase = ascii_lowercase_word(overridden_class.name.as_bytes());

    if !class_like_metadata.used_traits.contains(&appearing_lowercase)
        || !class_like_metadata.used_traits.contains(&overridden_lowercase)
    {
        return false;
    }

    appearing_lowercase != overridden_lowercase
}

/// Checks if this is an enum implementing BackedEnum/UnitEnum, which is allowed
/// to narrow the method signatures (e.g., `from(string)` instead of `from(int|string)`).
#[inline]
fn should_skip_enum_builtin_interface(class_like_metadata: &ClassLikeMetadata, interface_fqcn: &[u8]) -> bool {
    class_like_metadata.kind.is_enum() && (interface_fqcn == b"backedenum" || interface_fqcn == b"unitenum")
}

fn check_template_variance_positions<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
) where
    A: Arena,
{
    use mago_codex::ttype::template::variance::Variance;

    if class_like_metadata.template_variance.is_empty() {
        return;
    }

    let mut covariant_templates: Vec<Word> = Vec::new();
    let mut contravariant_templates: Vec<Word> = Vec::new();
    for (index, (template_name, _)) in class_like_metadata.template_types.iter().enumerate() {
        match class_like_metadata.template_variance.get(index) {
            Some(Variance::Covariant) => covariant_templates.push(*template_name),
            Some(Variance::Contravariant) => contravariant_templates.push(*template_name),
            _ => {}
        }
    }

    if covariant_templates.is_empty() && contravariant_templates.is_empty() {
        return;
    }

    let class_name = class_like_metadata.original_name;
    let own_entity = GenericParent::ClassLike(class_like_metadata.name);
    let mut findings: Vec<(Word, Variance, Span)> = Vec::new();

    for method_name in &class_like_metadata.methods {
        let Some(method) =
            context.codebase.get_method_by_id(&MethodIdentifier::new(class_like_metadata.name, *method_name))
        else {
            continue;
        };

        if let Some(method_metadata) = &method.method_metadata
            && (method_metadata.is_constructor || matches!(method_metadata.visibility, Visibility::Private))
        {
            continue;
        }

        let method_entity = GenericParent::FunctionLike((class_like_metadata.name, *method_name));
        let walker = TemplatePositionWalker {
            codebase: context.codebase,
            own_entity: &own_entity,
            method_entity: Some(&method_entity),
            covariant_templates: &covariant_templates,
            contravariant_templates: &contravariant_templates,
        };

        let mut positions: Vec<(&TypeMetadata, Variance)> = Vec::new();
        for parameter in &method.parameters {
            if let Some(type_metadata) = parameter.type_metadata.as_ref() {
                let polarity =
                    if parameter.flags.is_by_reference() { Variance::Invariant } else { Variance::Contravariant };
                positions.push((type_metadata, polarity));
            }

            if let Some(out_type) = parameter.out_type.as_ref() {
                positions.push((out_type, Variance::Covariant));
            }
        }

        if let Some(return_type) = method.return_type_metadata.as_ref() {
            positions.push((return_type, Variance::Covariant));
        }

        for (type_metadata, polarity) in positions {
            let mut misplaced = Vec::new();
            walker.walk(&type_metadata.type_union, TemplatePosition::new(polarity), 0, &mut misplaced);
            findings.extend(misplaced.into_iter().map(|(name, polarity)| (name, polarity, type_metadata.span)));
        }

        let assertion_span = method.name_span.unwrap_or(method.span);
        for assertions in method
            .assertions
            .values()
            .chain(method.if_true_assertions.values())
            .chain(method.if_false_assertions.values())
        {
            for asserted_type in assertions.iter().filter_map(|assertion| assertion.get_type()) {
                let mut misplaced = Vec::new();
                walker.walk(
                    &TUnion::from_atomic(asserted_type.clone()),
                    TemplatePosition::new(Variance::Covariant),
                    0,
                    &mut misplaced,
                );
                findings.extend(misplaced.into_iter().map(|(name, polarity)| (name, polarity, assertion_span)));
            }
        }
    }

    // Properties only constrain contravariant templates: covariant ones keep their former leniency.
    if !contravariant_templates.is_empty() {
        let walker = TemplatePositionWalker {
            codebase: context.codebase,
            own_entity: &own_entity,
            method_entity: None,
            covariant_templates: &[],
            contravariant_templates: &contravariant_templates,
        };

        for property in class_like_metadata.properties.values() {
            let Some(type_metadata) = property.type_metadata.as_ref().or(property.type_declaration_metadata.as_ref())
            else {
                continue;
            };

            let is_virtual = property.flags.is_virtual_property();
            let has_hook = |name: &[u8]| property.hooks.keys().any(|hook| hook.as_bytes().eq_ignore_ascii_case(name));
            let read_outside =
                !matches!(property.read_visibility, Visibility::Private) && (!is_virtual || has_hook(b"get"));
            let written_outside = !matches!(property.write_visibility, Visibility::Private)
                && !context
                    .codebase
                    .get_property_flags_on(class_like_metadata, class_like_metadata, property)
                    .is_readonly()
                && (!is_virtual || has_hook(b"set"));

            let polarity = match (read_outside, written_outside) {
                (true, true) => Variance::Invariant,
                (true, false) => Variance::Covariant,
                (false, true) => Variance::Contravariant,
                (false, false) => continue,
            };

            let mut misplaced = Vec::new();
            walker.walk(&type_metadata.type_union, TemplatePosition::new(polarity), 0, &mut misplaced);
            let span = property.name_span.or(property.span).unwrap_or(type_metadata.span);
            findings.extend(misplaced.into_iter().map(|(name, polarity)| (name, polarity, span)));
        }
    }

    let mut reported = HashSet::default();
    for (template_name, polarity, span) in findings {
        if !reported.insert((template_name, span)) {
            continue;
        }

        report_misplaced_template(context, class_name, &covariant_templates, template_name, polarity, span);
    }
}

/// A child's own variance-annotated template given to a parent's type parameter must keep its
/// variance there: a contravariant one only in a contravariant parameter, a covariant one not in a
/// contravariant parameter (the covariant one in an invariant parameter is reported on its own).
fn check_extended_template_variance<A>(
    context: &mut Context<'_, '_, A>,
    class_like_metadata: &ClassLikeMetadata,
    parent_metadata: &ClassLikeMetadata,
    parent_index: usize,
    extended_type: &TUnion,
    span: Span,
) where
    A: Arena,
{
    use mago_codex::ttype::template::variance::Variance;

    let mut covariant_templates: Vec<Word> = Vec::new();
    let mut contravariant_templates: Vec<Word> = Vec::new();
    for (index, (template_name, _)) in class_like_metadata.template_types.iter().enumerate() {
        match class_like_metadata.template_variance.get(index) {
            Some(Variance::Covariant) => covariant_templates.push(*template_name),
            Some(Variance::Contravariant) => contravariant_templates.push(*template_name),
            _ => {}
        }
    }

    if covariant_templates.is_empty() && contravariant_templates.is_empty() {
        return;
    }

    let parent_variance = parent_metadata.template_variance.get(parent_index).copied().unwrap_or(Variance::Invariant);
    let position = match parent_variance {
        Variance::Bivariant => return,
        Variance::Invariant => TemplatePosition::new(Variance::Invariant).lenient(),
        variance => TemplatePosition::new(variance),
    };

    let own_entity = GenericParent::ClassLike(class_like_metadata.name);
    let walker = TemplatePositionWalker {
        codebase: context.codebase,
        own_entity: &own_entity,
        method_entity: None,
        covariant_templates: &covariant_templates,
        contravariant_templates: &contravariant_templates,
    };

    let mut misplaced = Vec::new();
    walker.walk(extended_type, position, 0, &mut misplaced);

    let class_name = class_like_metadata.original_name;
    let parent_name = parent_metadata.original_name;
    let parent_template = parent_metadata.template_types.get_index(parent_index).map(|(name, _)| *name);
    for (template_name, polarity) in misplaced {
        let (child_variance, child_tag) = if covariant_templates.contains(&template_name) {
            ("covariant", "@template-covariant")
        } else {
            ("contravariant", "@template-contravariant")
        };

        let context_name = match polarity {
            Variance::Covariant => "a covariant",
            Variance::Contravariant => "a contravariant",
            _ => "an invariant",
        };

        let mut issue = Issue::error(format!(
            "Invalid template variance: the {child_variance} template `{template_name}` of `{class_name}` is used in {context_name} context."
        ))
        .with_annotation(Annotation::primary(span).with_message(format!("In the definition of `{class_name}`")))
        .with_note(format!("`{template_name}` is declared with `{child_tag}`, but it reaches `{parent_name}` where a {child_variance} template cannot keep its variance."));

        if let Some(parent_template) = parent_template {
            issue = issue
                .with_note(format!("`{parent_name}` declares its template `{parent_template}` as {parent_variance}."));
        }

        context.collector.report_with_code(
            IssueCode::InvalidTemplateParameter,
            issue.with_help(format!(
                "Make `{template_name}` invariant (`@template`), or give `{parent_name}` a type argument of matching variance."
            )),
        );
    }
}

fn report_misplaced_template<A>(
    context: &mut Context<'_, '_, A>,
    class_name: Word,
    covariant_templates: &[Word],
    template_name: Word,
    polarity: mago_codex::ttype::template::variance::Variance,
    span: Span,
) where
    A: Arena,
{
    use mago_codex::ttype::template::variance::Variance;

    let (variance, tag) = if covariant_templates.contains(&template_name) {
        ("Covariant", "@template-covariant")
    } else {
        ("Contravariant", "@template-contravariant")
    };

    let position = match polarity {
        Variance::Covariant => "an output position",
        Variance::Contravariant => "an input position",
        _ => "a position that is both read and written",
    };

    context.collector.report_with_code(
        IssueCode::InvalidTemplateParameter,
        Issue::error(format!("{variance} template parameter `{template_name}` cannot appear in {position}."))
            .with_annotation(
                Annotation::primary(span)
                    .with_message(format!("`{template_name}` is declared with `{tag}` on `{class_name}`")),
            )
            .with_note("A parameter is an input position and a return, a `@param-out`, an assertion or a property read from outside an output one; a by-reference parameter or a property written from outside is both.")
            .with_note("A callable's parameters and a contravariant type argument flip the position; an invariant type argument makes it both.")
            .with_help(format!("Declare `{template_name}` as invariant (`@template`), or move it out of {position}.")),
    );
}

/// Where a type sits: `Covariant` is read (an output), `Contravariant` written (an input),
/// `Invariant` both.
#[derive(Clone, Copy)]
struct TemplatePosition {
    polarity: mago_codex::ttype::template::variance::Variance,
    /// Covariant templates were never checked inside class-strings or through covariant and
    /// invariant type arguments (`compare(Option<T> $other)` in a covariant `Option<T>` is the
    /// accepted comparable pattern); only a contravariant type argument constrains them there.
    lenient_covariant: bool,
}

impl TemplatePosition {
    const fn new(polarity: mago_codex::ttype::template::variance::Variance) -> Self {
        Self { polarity, lenient_covariant: false }
    }

    const fn with_polarity(self, polarity: mago_codex::ttype::template::variance::Variance) -> Self {
        Self { polarity, ..self }
    }

    const fn lenient(self) -> Self {
        Self { lenient_covariant: true, ..self }
    }
}

struct TemplatePositionWalker<'walker> {
    codebase: &'walker CodebaseMetadata,
    own_entity: &'walker GenericParent,
    method_entity: Option<&'walker GenericParent>,
    covariant_templates: &'walker [Word],
    contravariant_templates: &'walker [Word],
}

impl TemplatePositionWalker<'_> {
    /// Collects the class's templates that sit where their variance forbids, with that position.
    fn walk(
        &self,
        union: &TUnion,
        position: TemplatePosition,
        depth: usize,
        misplaced: &mut Vec<(Word, mago_codex::ttype::template::variance::Variance)>,
    ) {
        use mago_codex::ttype::template::variance::Variance;

        if depth > 16 {
            return;
        }

        for atomic in union.types.as_ref() {
            match atomic {
                TAtomic::GenericParameter(generic) if &generic.defining_entity == self.own_entity => {
                    self.check(generic.parameter_name, position, misplaced);
                }
                // A method template the caller picks at an input position must meet its bound
                // there, so the bound takes that position.
                TAtomic::GenericParameter(generic)
                    if Some(&generic.defining_entity) == self.method_entity
                        && matches!(position.polarity, Variance::Contravariant) =>
                {
                    self.walk(&generic.constraint, position, depth + 1, misplaced);
                }
                TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
                    parameter_name,
                    defining_entity,
                    ..
                })) if defining_entity == self.own_entity => {
                    self.check(*parameter_name, position.lenient(), misplaced);
                }
                TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) => {
                    self.walk(
                        &TUnion::from_atomic(constraint.as_ref().clone()),
                        position.lenient(),
                        depth + 1,
                        misplaced,
                    );
                }
                TAtomic::Array(array) => {
                    let (key, value) = get_array_parameters(array, self.codebase);
                    self.walk(&key, position, depth + 1, misplaced);
                    self.walk(&value, position, depth + 1, misplaced);
                }
                TAtomic::Iterable(iterable) => {
                    self.walk(&iterable.key_type, position, depth + 1, misplaced);
                    self.walk(&iterable.value_type, position, depth + 1, misplaced);
                }
                TAtomic::Callable(TCallable::Signature(signature)) => {
                    for parameter in signature.get_parameters() {
                        if let Some(parameter_type) = parameter.get_type_signature() {
                            let flipped = position.with_polarity(position.polarity.flip());
                            self.walk(parameter_type, flipped, depth + 1, misplaced);
                        }
                    }

                    if let Some(return_type) = signature.get_return_type() {
                        self.walk(return_type, position, depth + 1, misplaced);
                    }
                }
                TAtomic::Object(TObject::Named(named)) => {
                    let Some(type_parameters) = named.get_type_parameters() else {
                        continue;
                    };

                    let metadata = self.codebase.get_class_like_by_name(named.name);
                    for (index, type_parameter) in type_parameters.iter().enumerate() {
                        let slot_variance = named
                            .get_variance(index)
                            .filter(|variance| !variance.is_invariant())
                            .or_else(|| metadata.and_then(|metadata| metadata.template_variance.get(index).copied()))
                            .unwrap_or(Variance::Invariant);

                        let argument_position = match slot_variance {
                            Variance::Bivariant => continue,
                            Variance::Covariant => position.lenient(),
                            Variance::Contravariant => position.with_polarity(position.polarity.flip()),
                            Variance::Invariant => position.with_polarity(Variance::Invariant).lenient(),
                        };

                        self.walk(type_parameter, argument_position, depth + 1, misplaced);
                    }
                }
                _ => {}
            }
        }
    }

    fn check(
        &self,
        template_name: Word,
        position: TemplatePosition,
        misplaced: &mut Vec<(Word, mago_codex::ttype::template::variance::Variance)>,
    ) {
        use mago_codex::ttype::template::variance::Variance;

        let is_misplaced = if self.covariant_templates.contains(&template_name) {
            !position.lenient_covariant && !matches!(position.polarity, Variance::Covariant)
        } else {
            self.contravariant_templates.contains(&template_name)
                && !matches!(position.polarity, Variance::Contravariant)
        };

        if is_misplaced && !misplaced.iter().any(|(name, _)| *name == template_name) {
            misplaced.push((template_name, position.polarity));
        }
    }
}

/// Rejects an uninhabitable diamond at the declaration site: a class-like
/// reaching one generic ancestor through two conflicting parameterizations
/// inherits a method whose return positions merge (by intersection) to an
/// uninhabited type, so no class could ever implement it. A class that declares
/// the method itself is left to the per-path override checks.
fn check_uninhabitable_diamonds<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
) where
    A: Arena,
{
    if class_like_metadata.template_extended_parameter_paths.is_empty() {
        return;
    }

    let class_name = class_like_metadata.original_name;
    let class_span = class_like_metadata.name_span.unwrap_or(class_like_metadata.span);

    let mut findings: Vec<(Word, Word, usize)> = Vec::new();
    for (ancestor_name, paths) in &class_like_metadata.template_extended_parameter_paths {
        if paths.len() < 2 {
            continue;
        }

        let Some(ancestor_metadata) = context.codebase.get_class_like_by_name(*ancestor_name) else {
            continue;
        };
        let ancestor_display = ancestor_metadata.original_name;

        for method_name in &ancestor_metadata.methods {
            let method_name = *method_name;

            if let Some(declaring_id) = class_like_metadata.declaring_method_ids.get(&method_name)
                && declaring_id.get_class_name() == class_like_metadata.name
            {
                continue;
            }

            let Some(method) = context.codebase.get_method_by_id(&MethodIdentifier::new(*ancestor_name, method_name))
            else {
                continue;
            };

            let Some(return_type) = &method.return_type_metadata else {
                continue;
            };
            if return_type.type_union.is_never() {
                continue;
            }

            let merged = get_substituted_method(method, class_like_metadata, *ancestor_name, context.codebase);
            if merged.return_type_metadata.as_ref().is_some_and(|r| r.type_union.is_never()) {
                findings.push((ancestor_display, method_name, paths.len()));
            }
        }
    }

    for (ancestor_display, method_name, path_count) in findings {
        context.collector.report_with_code(
            IssueCode::InvalidTemplateParameter,
            Issue::error(format!(
                "Diamond inheritance of `{ancestor_display}::{method_name}()` requires an uninhabited return type."
            ))
            .with_annotation(Annotation::primary(class_span).with_message(format!(
                "`{class_name}` reaches `{ancestor_display}` through {path_count} conflicting parameterizations"
            )))
            .with_note("A method return is a covariant position, so a diamond merges it by intersection.")
            .with_note(format!(
                "The parameterizations of `{ancestor_display}` give `{method_name}()` disjoint return types whose intersection is uninhabited, so no class could implement `{class_name}`."
            ))
            .with_help(
                "Constrain the template parameter with an object bound, since object intersections stay inhabitable, or remove one of the conflicting parameterizations.",
            ),
        );
    }
}

fn check_abstract_method_signatures<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    checked_signatures: &mut HashSet<(Word, Word)>,
) where
    A: Arena,
{
    for (method_name_atom, overridden_method_ids) in &class_like_metadata.overridden_method_ids {
        let Some(declaring_method_id) = class_like_metadata.declaring_method_ids.get(method_name_atom) else {
            continue;
        };

        let declaring_fqcn = declaring_method_id.get_class_name();
        let declaring_method_opt = context.codebase.get_method_by_id(declaring_method_id);

        let (method_fqcn, appearing_method) = if let Some(method) = declaring_method_opt {
            (declaring_fqcn, method)
        } else if let Some(appearing_method_id) = class_like_metadata.appearing_method_ids.get(method_name_atom) {
            let appearing_fqcn = appearing_method_id.get_class_name();
            let Some(method) =
                context.codebase.get_method_by_id(&MethodIdentifier::new(appearing_fqcn, *method_name_atom))
            else {
                continue;
            };

            (appearing_fqcn, method)
        } else {
            continue;
        };

        let overridden_declaring_classes: Vec<Word> =
            overridden_method_ids.values().map(|id| id.get_class_name()).collect();

        let has_real_parent = overridden_method_ids.values().any(|id| {
            context.codebase.get_method_by_id(id).is_some_and(|parent_method| !parent_method.flags.is_magic_method())
        });

        for parent_declaring_method_id in overridden_method_ids.values() {
            let declaring_class_name = parent_declaring_method_id.get_class_name();
            let declaring_class_name_str = declaring_class_name.as_ref();

            if declaring_method_id == parent_declaring_method_id {
                continue;
            }

            if overridden_declaring_classes.iter().any(|other| {
                *other != declaring_class_name
                    && context.codebase.is_instance_of(other.as_bytes(), declaring_class_name_str)
            }) {
                continue;
            }

            if has_real_parent
                && context
                    .codebase
                    .get_method_by_id(parent_declaring_method_id)
                    .is_some_and(|parent_method| parent_method.flags.is_magic_method())
            {
                continue;
            }

            if !checked_signatures.insert((declaring_class_name, *method_name_atom)) {
                continue;
            }

            if let Some(parent_name) = class_like_metadata.direct_parent_class
                && context.codebase.is_instance_of(parent_name.as_bytes(), declaring_class_name_str)
                && context.codebase.get_class_like_by_name(parent_name).is_some_and(|parent| {
                    parent.declaring_method_ids.get(method_name_atom) == Some(declaring_method_id)
                })
            {
                continue;
            }

            let Some(overridden_method) = context.codebase.get_declaring_method_by_id(parent_declaring_method_id)
            else {
                continue;
            };

            if !overridden_method.is_available_in_version(context.settings.version) {
                continue;
            }

            let Some(overridden_class) = context.codebase.get_class_like_by_name(declaring_class_name) else {
                continue;
            };

            let Some(appearing_class) = context.codebase.get_class_like_by_name(method_fqcn) else {
                continue;
            };

            if should_skip_trait_to_trait_conflict(
                appearing_class,
                appearing_method,
                overridden_class,
                overridden_method,
                class_like_metadata,
            ) {
                continue;
            }

            if should_skip_enum_builtin_interface(class_like_metadata, declaring_class_name_str) {
                continue;
            }

            let final_parent_class = class_like_metadata.direct_parent_class.and_then(|parent_name| {
                let exposed_parent = MethodIdentifier::new(parent_name, *method_name_atom);
                if context.codebase.get_declaring_method_identifier(&exposed_parent) != *parent_declaring_method_id
                    || !context.codebase.method_is_final(parent_name.as_bytes(), method_name_atom.as_bytes())
                {
                    return None;
                }

                let parent = context.codebase.get_class_like_by_name(parent_name)?;
                let appearing_name = parent
                    .appearing_method_ids
                    .get(method_name_atom)
                    .map_or(parent_name, MethodIdentifier::get_class_name);
                context.codebase.get_class_like_by_name(appearing_name).or(Some(parent))
            });

            let substituted_overridden_method =
                get_substituted_method(overridden_method, class_like_metadata, declaring_class_name, context.codebase);

            let substituted_appearing_method =
                get_substituted_method(appearing_method, class_like_metadata, method_fqcn, context.codebase);

            let overridden_scope = if overridden_class.kind.is_trait() {
                class_like_metadata
                    .direct_parent_class
                    .and_then(|parent_name| context.codebase.get_class_like_by_name(parent_name))
                    .and_then(|parent| parent.appearing_method_ids.get(method_name_atom))
                    .map_or(declaring_class_name, MethodIdentifier::get_class_name)
            } else {
                declaring_class_name
            };

            let mut issues = method_signature::validate_method_signature_compatibility(
                context.codebase,
                if appearing_class.kind.is_trait() || returns_static(overridden_method) {
                    class_like_metadata.name
                } else {
                    method_fqcn
                },
                overridden_scope,
                &substituted_appearing_method,
                &substituted_overridden_method,
                final_parent_class.is_some(),
            );

            if context.settings.check_throw_type_covariance
                && let Some(issue) = method_signature::validate_method_throw_type_covariance(
                    context.codebase,
                    class_like_metadata
                        .appearing_method_ids
                        .get(method_name_atom)
                        .map_or(method_fqcn, MethodIdentifier::get_class_name),
                    class_like_metadata.name,
                    overridden_scope,
                    &substituted_appearing_method,
                    &substituted_overridden_method,
                )
            {
                issues.push(issue);
            }

            if issues.is_empty() {
                continue;
            }

            let error_span = if appearing_class.kind.is_trait() {
                class_like_metadata.name_span.unwrap_or(class_like_metadata.span)
            } else {
                appearing_method.name_span.unwrap_or(appearing_method.span)
            };

            for incompatibility in issues {
                report_signature_compatibility_issue(
                    context,
                    class_like_metadata,
                    final_parent_class.unwrap_or(overridden_class),
                    *method_name_atom,
                    appearing_method,
                    incompatibility,
                    error_span,
                );
            }
        }
    }
}

fn check_trait_method_conflicts<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    members: &'ast [ClassLikeMember<'arena>],
) where
    A: Arena,
{
    let mut trait_uses: Vec<(&'ast TraitUse<'arena>, Vec<Word>)> = Vec::new();

    for member in members {
        if let ClassLikeMember::TraitUse(trait_use) = member {
            let mut trait_names = Vec::new();
            for trait_name_id in &trait_use.trait_names {
                let (trait_fqcn, _) = context.scope.resolve(NameKind::Default, trait_name_id.value());
                trait_names.push(word(&trait_fqcn));
            }
            trait_uses.push((trait_use, trait_names));
        }
    }

    for i in 0..trait_uses.len() {
        let (first_trait_use, first_traits) = &trait_uses[i];

        for k in 0..first_traits.len() {
            for l in (k + 1)..first_traits.len() {
                let first_trait_fqcn = &first_traits[k];
                let second_trait_fqcn = &first_traits[l];

                let Some(first_trait_metadata) = context.codebase.get_class_like_by_name(*first_trait_fqcn) else {
                    continue;
                };
                let Some(second_trait_metadata) = context.codebase.get_class_like_by_name(*second_trait_fqcn) else {
                    continue;
                };

                for (method_name, first_method_id) in &first_trait_metadata.declaring_method_ids {
                    if let Some(second_method_id) = second_trait_metadata.declaring_method_ids.get(method_name) {
                        let Some(first_method) = context.codebase.get_declaring_method_by_id(&MethodIdentifier::new(
                            first_method_id.get_class_name(),
                            *method_name,
                        )) else {
                            continue;
                        };

                        let Some(second_method) = context.codebase.get_declaring_method_by_id(&MethodIdentifier::new(
                            second_method_id.get_class_name(),
                            *method_name,
                        )) else {
                            continue;
                        };

                        let first_is_abstract = first_method.method_metadata.as_ref().is_some_and(|m| m.is_abstract);
                        let second_is_abstract = second_method.method_metadata.as_ref().is_some_and(|m| m.is_abstract);

                        if first_is_abstract || second_is_abstract {
                            let issues = method_signature::validate_method_signature_compatibility(
                                context.codebase,
                                class_like_metadata.name,
                                class_like_metadata.name,
                                second_method,
                                first_method,
                                false,
                            );

                            for incompatibility in issues {
                                let trait_use_span = first_trait_use.span();

                                report_signature_compatibility_issue(
                                    context,
                                    class_like_metadata,
                                    first_trait_metadata,
                                    *method_name,
                                    second_method,
                                    incompatibility,
                                    trait_use_span,
                                );
                            }
                        }
                    }
                }
            }
        }

        for (second_trait_use, second_traits) in trait_uses.iter().skip(i + 1) {
            for first_trait_fqcn in first_traits {
                let Some(first_trait_metadata) = context.codebase.get_class_like_by_name(*first_trait_fqcn) else {
                    continue;
                };

                for second_trait_fqcn in second_traits {
                    let Some(second_trait_metadata) = context.codebase.get_class_like_by_name(*second_trait_fqcn)
                    else {
                        continue;
                    };

                    for (method_name, first_method_id) in &first_trait_metadata.declaring_method_ids {
                        if let Some(second_method_id) = second_trait_metadata.declaring_method_ids.get(method_name) {
                            let Some(first_method) = context.codebase.get_declaring_method_by_id(
                                &MethodIdentifier::new(first_method_id.get_class_name(), *method_name),
                            ) else {
                                continue;
                            };
                            let Some(second_method) = context.codebase.get_declaring_method_by_id(
                                &MethodIdentifier::new(second_method_id.get_class_name(), *method_name),
                            ) else {
                                continue;
                            };

                            let first_is_abstract =
                                first_method.method_metadata.as_ref().is_some_and(|m| m.is_abstract);
                            let second_is_abstract =
                                second_method.method_metadata.as_ref().is_some_and(|m| m.is_abstract);

                            if first_is_abstract || second_is_abstract {
                                let issues = method_signature::validate_method_signature_compatibility(
                                    context.codebase,
                                    class_like_metadata.name,
                                    class_like_metadata.name,
                                    second_method,
                                    first_method,
                                    false,
                                );

                                for incompatibility in issues {
                                    let second_trait_use_span = second_trait_use.span();

                                    report_signature_compatibility_issue(
                                        context,
                                        class_like_metadata,
                                        first_trait_metadata,
                                        *method_name,
                                        second_method,
                                        incompatibility,
                                        second_trait_use_span,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn check_trait_property_conflicts<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    members: &'ast [ClassLikeMember<'arena>],
) where
    A: Arena,
{
    let mut trait_uses: Vec<(&'ast TraitUse<'arena>, Vec<Word>)> = Vec::new();

    for member in members {
        if let ClassLikeMember::TraitUse(trait_use) = member {
            let mut trait_names = Vec::new();
            for trait_name_id in &trait_use.trait_names {
                let (trait_fqcn, _) = context.scope.resolve(NameKind::Default, trait_name_id.value());
                trait_names.push(word(&trait_fqcn));
            }
            trait_uses.push((trait_use, trait_names));
        }
    }

    let mut class_properties: IndexMap<Word, &PropertyMetadata> = IndexMap::new();
    for (property_name, property_metadata) in class_like_metadata.properties.iter().sorted_by_key(|(k, _)| *k) {
        if let Some(declaring_class) = class_like_metadata.declaring_property_ids.get(property_name)
            && declaring_class == &class_like_metadata.name
        {
            class_properties.insert(*property_name, property_metadata);
        }
    }

    for i in 0..trait_uses.len() {
        let (first_trait_use, first_traits) = &trait_uses[i];

        for k in 0..first_traits.len() {
            for l in (k + 1)..first_traits.len() {
                let first_trait_fqcn = &first_traits[k];
                let second_trait_fqcn = &first_traits[l];

                let Some(first_trait_metadata) = context.codebase.get_class_like(first_trait_fqcn.as_ref()) else {
                    continue;
                };
                let Some(second_trait_metadata) = context.codebase.get_class_like(second_trait_fqcn.as_ref()) else {
                    continue;
                };

                for (property_name, first_property) in first_trait_metadata.properties.iter().sorted_by_key(|(k, _)| *k)
                {
                    let Some(second_property) = second_trait_metadata.properties.get(property_name) else {
                        continue;
                    };

                    let Err(conflict) = check_property_compatibility(first_property, second_property) else {
                        continue;
                    };

                    report_trait_property_conflict(
                        context,
                        class_like_metadata.name,
                        *property_name,
                        *first_trait_fqcn,
                        *second_trait_fqcn,
                        first_trait_use.span(),
                        conflict,
                    );
                }
            }
        }

        for (second_trait_use, second_traits) in trait_uses.iter().skip(i + 1) {
            for first_trait_fqcn in first_traits {
                let Some(first_trait_metadata) = context.codebase.get_class_like(first_trait_fqcn.as_ref()) else {
                    continue;
                };

                for second_trait_fqcn in second_traits {
                    let Some(second_trait_metadata) = context.codebase.get_class_like(second_trait_fqcn.as_ref())
                    else {
                        continue;
                    };

                    for (property_name, first_property) in
                        first_trait_metadata.properties.iter().sorted_by_key(|(k, _)| *k)
                    {
                        let Some(second_property) = second_trait_metadata.properties.get(property_name) else {
                            continue;
                        };

                        let Err(conflict) = check_property_compatibility(first_property, second_property) else {
                            continue;
                        };

                        report_trait_property_conflict(
                            context,
                            class_like_metadata.name,
                            *property_name,
                            *first_trait_fqcn,
                            *second_trait_fqcn,
                            second_trait_use.span(),
                            conflict,
                        );
                    }
                }
            }
        }

        for first_trait_fqcn in first_traits {
            let Some(first_trait_metadata) = context.codebase.get_class_like(first_trait_fqcn.as_ref()) else {
                continue;
            };

            for (property_name, trait_property) in first_trait_metadata.properties.iter().sorted_by_key(|(k, _)| *k) {
                let Some(class_property) = class_properties.get(property_name) else {
                    continue;
                };

                let Err(conflict) = check_property_compatibility(trait_property, class_property) else {
                    continue;
                };

                let conflict_span = members
                    .iter()
                    .find_map(|member| {
                        if let ClassLikeMember::Property(prop) = member {
                            match prop {
                                Property::Plain(plain_prop) => {
                                    for item in &plain_prop.items {
                                        let var_name = Word::from(item.variable().name);
                                        if var_name == *property_name {
                                            return Some(prop.span());
                                        }
                                    }
                                }
                                Property::Hooked(hooked_prop) => {
                                    let var_name = Word::from(hooked_prop.item.variable().name);
                                    if var_name == *property_name {
                                        return Some(prop.span());
                                    }
                                }
                            }
                        }
                        None
                    })
                    .unwrap_or_else(|| first_trait_use.span());

                report_trait_property_conflict(
                    context,
                    class_like_metadata.name,
                    *property_name,
                    *first_trait_fqcn,
                    class_like_metadata.name,
                    conflict_span,
                    conflict,
                );
            }
        }
    }
}

/// Check if two properties are compatible, returns Err with specific conflict type if not
fn check_property_compatibility(prop1: &PropertyMetadata, prop2: &PropertyMetadata) -> Result<(), PropertyConflict> {
    // PHP 8.4: Conflict resolution between hooked properties is not supported
    if !prop1.hooks.is_empty() || !prop2.hooks.is_empty() {
        return Err(PropertyConflict::HookedProperty);
    }

    if prop1.read_visibility != prop2.read_visibility || prop1.write_visibility != prop2.write_visibility {
        return Err(PropertyConflict::Visibility(
            prop1.read_visibility,
            prop1.write_visibility,
            prop2.read_visibility,
            prop2.write_visibility,
        ));
    }

    if prop1.flags.is_static() != prop2.flags.is_static() {
        return Err(PropertyConflict::Static(prop1.flags.is_static(), prop2.flags.is_static()));
    }

    if prop1.flags.is_native_readonly() != prop2.flags.is_native_readonly() {
        return Err(PropertyConflict::Readonly(prop1.flags.is_native_readonly(), prop2.flags.is_native_readonly()));
    }

    let declared1 = prop1.type_declaration_metadata.as_ref().map(|t| normalize_property_type(&t.type_union));
    let declared2 = prop2.type_declaration_metadata.as_ref().map(|t| normalize_property_type(&t.type_union));
    match (&declared1, &declared2) {
        (Some(t1), Some(t2)) => {
            let sorted_ids = |union: &TUnion| union.types.iter().map(TAtomic::get_id).sorted().collect::<Vec<_>>();
            let equivalent = sorted_ids(t1) == sorted_ids(t2);
            if !equivalent {
                return Err(PropertyConflict::Type(Some(t1.get_id()), Some(t2.get_id())));
            }
        }
        (Some(t1), None) => {
            return Err(PropertyConflict::Type(Some(t1.get_id()), None));
        }
        (None, Some(t2)) => {
            return Err(PropertyConflict::Type(None, Some(t2.get_id())));
        }
        (None, None) => {}
    }

    // An untyped property without a default holds `null`; an int default of a float property is a float.
    let effective_default =
        |property: &PropertyMetadata, declared: Option<&TUnion>| match (&property.default_type_metadata, declared) {
            (Some(default), Some(declared)) => Some(store_ints_as_floats(declared, default.type_union.clone())),
            (Some(default), None) => Some(default.type_union.clone()),
            (None, None) => Some(get_null()),
            (None, Some(_)) => None,
        };

    match (effective_default(prop1, declared1.as_ref()), effective_default(prop2, declared2.as_ref())) {
        (Some(d1), Some(d2)) => {
            if d1.get_id() != d2.get_id() {
                return Err(PropertyConflict::Default(Some(d1.get_id()), Some(d2.get_id())));
            }
        }
        (Some(d1), None) => {
            return Err(PropertyConflict::Default(Some(d1.get_id()), None));
        }
        (None, Some(d2)) => {
            return Err(PropertyConflict::Default(None, Some(d2.get_id())));
        }
        (None, None) => {}
    }

    Ok(())
}

/// PHP compares `iterable` as `Traversable|array`.
fn normalize_property_type(declared: &TUnion) -> TUnion {
    let mut types = Vec::with_capacity(declared.types.len());
    for atomic in declared.types.iter() {
        match atomic {
            TAtomic::Iterable(_) => {
                types.push(TAtomic::Object(TObject::Named(TNamedObject::new(word("Traversable")))));
                types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                    Arc::new(get_arraykey()),
                    Arc::new(get_mixed()),
                ))));
            }
            _ => types.push(atomic.clone()),
        }
    }

    TUnion::from_vec(types)
}

fn report_trait_property_conflict<A>(
    context: &mut Context<'_, '_, A>,
    class_name: Word,
    property_name: Word,
    trait1_name: Word,
    trait2_name: Word,
    conflict_span: Span,
    conflict: PropertyConflict,
) where
    A: Arena,
{
    let conflict_description = conflict.describe();
    let issue_code = conflict.get_issue_code();

    context.collector.report_with_code(
        issue_code,
        Issue::error(format!(
            "Property `{property_name}` is defined differently in `{trait1_name}` and `{trait2_name}` used by `{class_name}`: {conflict_description}"
        ))
        .with_annotation(Annotation::primary(conflict_span).with_message("Conflicting property definitions"))
        .with_note(format!("In PHP, this will cause a fatal error: '{trait1_name} and {trait2_name} define the same property ({property_name}) in the composition of {class_name}. However, the definition differs and is considered incompatible.'"))
        .with_help("Ensure both sources define the property identically (same visibility, type, default value, and modifiers), or use only one source."),
    );
}

/// Apply template parameter substitution to a method's parameter, return, and throw types
///
/// For example, if interface has `K` and `V` template parameters, and the implementation
/// maps them to `TKey` and `TValue`, this function replaces all occurrences of `K` with `TKey`
/// and `V` with `TValue` in the method signature and throw contract.
///
/// Gets the substituted method by applying template parameter mapping from the class.
/// Returns the original method if no template substitution is needed.
#[inline]
fn get_substituted_method<'method>(
    method: &'method FunctionLikeMetadata,
    class_like_metadata: &ClassLikeMetadata,
    parent_class_name: Word,
    codebase: &CodebaseMetadata,
) -> Cow<'method, FunctionLikeMetadata> {
    let parameterizations: Vec<&IndexMap<Word, TUnion, RandomState>> =
        match class_like_metadata.template_extended_parameter_paths.get(&parent_class_name) {
            Some(paths) if !paths.is_empty() => paths.iter().collect(),
            _ => match class_like_metadata.template_extended_parameters.get(&parent_class_name) {
                Some(mapping) if !mapping.is_empty() => vec![mapping],
                _ => return Cow::Borrowed(method),
            },
        };

    let mut substituted = parameterizations.into_iter().map(|mapping| {
        let mut template_result = TemplateResult::default();
        for (template_name, concrete_type) in mapping {
            template_result.add_lower_bound(
                *template_name,
                GenericParent::ClassLike(parent_class_name),
                concrete_type.clone(),
            );
        }

        apply_template_substitution_to_method(method, &template_result, codebase)
    });

    let Some(mut merged) = substituted.next() else {
        return Cow::Borrowed(method);
    };

    for other in substituted {
        merge_method_signature_into(&mut merged, &other, codebase);
    }

    Cow::Owned(merged)
}

/// Folds one parameterization of an inherited method into the running merge:
/// parameter positions widen to the union of all paths, the return position
/// narrows to the intersection. This synthesises the diamond-merged contract an
/// implementer must satisfy.
fn merge_method_signature_into(
    merged: &mut FunctionLikeMetadata,
    other: &FunctionLikeMetadata,
    codebase: &CodebaseMetadata,
) {
    for (index, parameter) in merged.parameters.iter_mut().enumerate() {
        let Some(other_parameter) = other.parameters.get(index) else {
            continue;
        };

        join_type_metadata(parameter.type_metadata.as_mut(), other_parameter.type_metadata.as_ref(), codebase);
        join_type_metadata(
            parameter.type_declaration_metadata.as_mut(),
            other_parameter.type_declaration_metadata.as_ref(),
            codebase,
        );
    }

    meet_type_metadata(merged.return_type_metadata.as_mut(), other.return_type_metadata.as_ref(), codebase);
    meet_type_metadata(
        merged.return_type_declaration_metadata.as_mut(),
        other.return_type_declaration_metadata.as_ref(),
        codebase,
    );

    let merged_throw_type = get_declared_method_throw_type(merged, codebase);
    let other_throw_type = get_declared_method_throw_type(other, codebase);
    let merged_throw_type = match (merged_throw_type, other_throw_type) {
        (Some(merged), Some(other)) => {
            let type_union =
                intersect_union_types(&merged.type_union, &other.type_union, codebase).unwrap_or_else(get_never);

            let mut merged_type = merged;
            merged_type.type_union = type_union;

            Some(merged_type)
        }
        (Some(merged), None) => Some(merged),
        (None, Some(other)) => Some(other),
        (None, None) => None,
    };

    merged.thrown_types = merged_throw_type.into_iter().collect();
}

/// Combines explicit throw annotations into a single effective contract.
///
/// An absent annotation is represented by `None` and means `Throwable`; an explicit `@throws void`
/// is represented by `Some(never)`. The caller intersects contracts from separate inheritance paths.
fn get_declared_method_throw_type(method: &FunctionLikeMetadata, codebase: &CodebaseMetadata) -> Option<TypeMetadata> {
    let inherits_docs = method.flags.inherits_docs();
    let mut declared_throw_types =
        method.thrown_types.iter().filter(|thrown_type| !thrown_type.inferred || inherits_docs);
    let first_throw_type = declared_throw_types.next()?;
    let mut throw_type = get_never();

    for thrown_type in std::iter::once(first_throw_type).chain(declared_throw_types) {
        let mut thrown_type_union = thrown_type.type_union.clone();
        if thrown_type_union.is_void() {
            continue;
        }

        thrown_type_union.types.to_mut().retain(|atomic| !atomic.is_void());
        if thrown_type_union.is_never() {
            continue;
        }

        throw_type = combine_union_types(&throw_type, &thrown_type_union, codebase, CombinerOptions::default());
    }

    let mut throw_type_metadata = first_throw_type.clone();
    throw_type_metadata.type_union = throw_type;
    throw_type_metadata.inferred = false;

    Some(throw_type_metadata)
}

fn join_type_metadata(target: Option<&mut TypeMetadata>, other: Option<&TypeMetadata>, codebase: &CodebaseMetadata) {
    if let (Some(target), Some(other)) = (target, other) {
        target.type_union =
            combine_union_types(&target.type_union, &other.type_union, codebase, CombinerOptions::default());
    }
}

fn meet_type_metadata(target: Option<&mut TypeMetadata>, other: Option<&TypeMetadata>, codebase: &CodebaseMetadata) {
    if let (Some(target), Some(other)) = (target, other) {
        target.type_union =
            intersect_union_types(&target.type_union, &other.type_union, codebase).unwrap_or_else(get_never);
    }
}

fn apply_template_substitution_to_method(
    method: &FunctionLikeMetadata,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
) -> FunctionLikeMetadata {
    let mut substituted_method = method.clone();

    for param in &mut substituted_method.parameters {
        if let Some(type_metadata) = &mut param.type_metadata {
            type_metadata.type_union =
                inferred_type_replacer::replace(&type_metadata.type_union, template_result, codebase);
        }
    }

    if let Some(return_type) = &mut substituted_method.return_type_declaration_metadata {
        return_type.type_union = inferred_type_replacer::replace(&return_type.type_union, template_result, codebase);
    }

    if let Some(return_type) = &mut substituted_method.return_type_metadata {
        return_type.type_union = inferred_type_replacer::replace(&return_type.type_union, template_result, codebase);
    }

    for thrown_type in &mut substituted_method.thrown_types {
        thrown_type.type_union = inferred_type_replacer::replace(&thrown_type.type_union, template_result, codebase);
    }

    substituted_method
}

fn check_interface_method_signatures<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    interface_metadata: &'ctx ClassLikeMetadata,
    checked_signatures: &mut HashSet<(Word, Word)>,
) where
    A: Arena,
{
    let interface_fqcn_str: &[u8] = interface_metadata.name.as_ref();
    if should_skip_enum_builtin_interface(class_like_metadata, interface_fqcn_str) {
        return;
    }

    for (method_name_atom, interface_method_id) in &interface_metadata.declaring_method_ids {
        let interface_fqcn_word = interface_method_id.get_class_name();
        let interface_fqcn_str = interface_fqcn_word.as_bytes();

        let Some(interface_method) =
            context.codebase.get_declaring_method_by_id(&MethodIdentifier::new(interface_fqcn_word, *method_name_atom))
        else {
            continue;
        };

        let Some(class_method_id) = class_like_metadata.declaring_method_ids.get(method_name_atom) else {
            continue;
        };

        let class_fqcn_word = class_method_id.get_class_name();
        let class_fqcn_str = class_fqcn_word.as_bytes();
        let Some(class_method) =
            context.codebase.get_declaring_method_by_id(&MethodIdentifier::new(class_fqcn_word, *method_name_atom))
        else {
            continue;
        };

        if should_skip_same_method(class_fqcn_str, interface_fqcn_str) {
            continue;
        }

        if interface_method.flags.is_magic_method()
            && class_like_metadata.overridden_method_ids.get(method_name_atom).is_some_and(|entries| {
                entries.values().any(|id| {
                    context
                        .codebase
                        .get_method_by_id(id)
                        .is_some_and(|parent_method| !parent_method.flags.is_magic_method())
                })
            })
        {
            continue;
        }

        if !checked_signatures.insert((interface_method_id.get_class_name(), *method_name_atom)) {
            continue;
        }

        let substituted_interface_method = get_substituted_method(
            interface_method,
            class_like_metadata,
            interface_method_id.get_class_name(),
            context.codebase,
        );

        let substituted_class_method = get_substituted_method(
            class_method,
            class_like_metadata,
            class_method_id.get_class_name(),
            context.codebase,
        );

        let method_scope = if returns_static(interface_method)
            || context.codebase.get_class_like_by_name(class_fqcn_word).is_some_and(|c| c.kind.is_trait())
        {
            class_like_metadata.name
        } else {
            class_fqcn_word
        };

        let mut issues = method_signature::validate_method_signature_compatibility(
            context.codebase,
            method_scope,
            interface_fqcn_word,
            &substituted_class_method,
            &substituted_interface_method,
            false,
        );

        if context.settings.check_throw_type_covariance
            && let Some(issue) = method_signature::validate_method_throw_type_covariance(
                context.codebase,
                class_like_metadata
                    .appearing_method_ids
                    .get(method_name_atom)
                    .map_or(class_fqcn_word, MethodIdentifier::get_class_name),
                class_like_metadata.name,
                interface_fqcn_word,
                &substituted_class_method,
                &substituted_interface_method,
            )
        {
            issues.push(issue);
        }

        for incompatibility in issues {
            // Use the method span as primary location (where the issue actually is)
            let method_span = class_method.name_span.unwrap_or(class_method.span);

            // Get the actual declaring class for error reporting
            let declaring_class =
                context.codebase.get_class_like_by_name(interface_fqcn_word).unwrap_or(interface_metadata);

            report_signature_compatibility_issue(
                context,
                class_like_metadata,
                declaring_class,
                *method_name_atom,
                class_method,
                incompatibility,
                method_span,
            );
        }
    }
}

fn report_signature_compatibility_issue<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    child_class: &'ctx ClassLikeMetadata,
    parent_class: &'ctx ClassLikeMetadata,
    method_name: Word,
    parent_method: &FunctionLikeMetadata,
    incompatibility: SignatureCompatibilityIssue,
    primary_span: Span,
) where
    A: Arena,
{
    let child_name = child_class.original_name;
    let parent_name = parent_class.original_name;
    let child_class_span = child_class.name_span.unwrap_or(child_class.span);
    let parent_class_span = parent_class.name_span.unwrap_or(parent_class.span);

    use method_signature::SignatureCompatibilityIssue;

    match incompatibility {
        SignatureCompatibilityIssue::FinalMethodOverride => {
            context.collector.report_with_code(
                IssueCode::OverrideFinalMethod,
                Issue::error(format!("Cannot override final method `{parent_name}::{method_name}()`"))
                    .with_annotation(
                        Annotation::primary(primary_span).with_message("Attempting to override final method here"),
                    )
                    .with_annotation(
                        Annotation::secondary(parent_class_span)
                            .with_message(format!("Method `{parent_name}::{method_name}()` is declared as final")),
                    )
                    .with_annotation(
                        Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                    )
                    .with_note("Final methods cannot be overridden in child classes or traits.")
                    .with_help(format!(
                        "Remove the method `{method_name}()` from `{child_name}`, or remove the final modifier from the parent method."
                    )),
            );
        }
        SignatureCompatibilityIssue::StaticModifierMismatch { child_is_static, parent_is_static: _ } => {
            let (child_modifier, parent_modifier) =
                if child_is_static { ("static", "non-static") } else { ("non-static", "static") };

            context.collector.report_with_code(
                IssueCode::IncompatibleStaticModifier,
                Issue::error(format!(
                    "Cannot make {parent_modifier} method `{parent_name}::{method_name}()` {child_modifier} in class `{child_name}`"
                ))
                .with_annotation(
                    Annotation::primary(primary_span)
                        .with_message(format!("This method is {child_modifier} but should be {parent_modifier}")),
                )
                .with_annotation(Annotation::secondary(parent_class_span).with_message(format!(
                    "`{parent_name}::{method_name}()` is defined as {parent_modifier} here"
                )))
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("The static modifier must match exactly between parent and child methods.")
                .with_help(format!("Change the method in `{child_name}` to be {parent_modifier} like the parent.")),
            );
        }
        SignatureCompatibilityIssue::VisibilityNarrowed { child_visibility, parent_visibility } => {
            context.collector.report_with_code(
                IssueCode::IncompatibleVisibility,
                Issue::error(format!(
                    "Visibility of `{child_name}::{method_name}()` must not be narrowed from {parent_visibility} to {child_visibility}"
                ))
                .with_annotation(Annotation::primary(primary_span).with_message(format!(
                    "Method declared as {child_visibility} but should be {parent_visibility} or wider"
                )))
                .with_annotation(Annotation::secondary(parent_class_span).with_message(format!(
                    "Parent method `{parent_name}::{method_name}()` is declared as {parent_visibility} here"
                )))
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("Visibility can only be widened (e.g., protected → public) not narrowed.")
                .with_help(format!("Change the visibility to {parent_visibility} or wider.")),
            );
        }
        SignatureCompatibilityIssue::ParameterCountMismatch { child_required_count, parent_required_count } => {
            context.collector.report_with_code(
                IssueCode::IncompatibleParameterCount,
                Issue::error(format!(
                    "`{child_name}::{method_name}()` must accept at least {parent_required_count} required parameters like `{parent_name}::{method_name}()`"
                ))
                .with_annotation(Annotation::primary(primary_span).with_message(format!(
                    "Method requires {child_required_count} parameters but parent requires {parent_required_count}"
                )))
                .with_annotation(Annotation::secondary(parent_class_span).with_message(format!(
                    "Parent method `{parent_name}::{method_name}()` requires {parent_required_count} parameters"
                )))
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("Child methods must accept at least as many required parameters as the parent.")
                .with_help("Add optional parameters or reduce the number of required parameters in the child method."),
            );
        }
        SignatureCompatibilityIssue::VariadicParameterDropped => {
            context.collector.report_with_code(
                IssueCode::IncompatibleParameterCount,
                Issue::error(format!(
                    "`{child_name}::{method_name}()` must have a variadic parameter like `{parent_name}::{method_name}()`"
                ))
                .with_annotation(
                    Annotation::primary(primary_span).with_message("This method does not accept any number of arguments"),
                )
                .with_annotation(
                    Annotation::secondary(parent_class_span)
                        .with_message(format!("Parent method `{parent_name}::{method_name}()` is variadic")),
                )
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("PHP refuses an override that accepts fewer arguments than the method it overrides.")
                .with_help("Keep a variadic parameter in the child method."),
            );
        }
        SignatureCompatibilityIssue::IncompatibleParameterType { parameter_index, child_type, parent_type } => {
            let param_name: String = parent_method
                .parameters
                .get(parameter_index)
                .or_else(|| parent_method.parameters.last().filter(|parameter| parameter.flags.is_variadic()))
                .map_or_else(|| "unknown".to_string(), |p| p.name.0.to_string());

            context.collector.report_with_code(
                IssueCode::IncompatibleParameterType,
                Issue::error(format!(
                    "Parameter `{param_name}` of `{child_name}::{method_name}()` expects type `{child_type}` but parent `{parent_name}::{method_name}()` expects type `{parent_type}`"
                ))
                .with_annotation(Annotation::primary(primary_span).with_message(format!(
                    "Parameter `{param_name}` expects type `{child_type}` but parent expects `{parent_type}`"
                )))
                .with_annotation(
                    Annotation::secondary(parent_class_span).with_message(format!(
                        "Parent method `{parent_name}::{method_name}()` parameter defined here"
                    )),
                )
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("Parameter types must be contravariant: child must accept equal or wider types than parent.")
                .with_help("Change the parameter type to be compatible with the parent method."),
            );
        }
        SignatureCompatibilityIssue::ParameterByReferenceMismatch { parameter_index, child_is_by_reference } => {
            let param_name: String = parent_method
                .parameters
                .get(parameter_index)
                .or_else(|| parent_method.parameters.last().filter(|parameter| parameter.flags.is_variadic()))
                .map_or_else(|| "unknown".to_string(), |p| p.name.0.to_string());
            let (child_passing, parent_passing) =
                if child_is_by_reference { ("by reference", "by value") } else { ("by value", "by reference") };

            context.collector.report_with_code(
                IssueCode::IncompatibleParameterType,
                Issue::error(format!(
                    "Parameter `{param_name}` of `{child_name}::{method_name}()` is passed {child_passing} but parent `{parent_name}::{method_name}()` takes it {parent_passing}"
                ))
                .with_annotation(Annotation::primary(primary_span).with_message(format!(
                    "Parameter `{param_name}` is passed {child_passing} here"
                )))
                .with_annotation(
                    Annotation::secondary(parent_class_span).with_message(format!(
                        "Parent method `{parent_name}::{method_name}()` takes it {parent_passing}"
                    )),
                )
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("PHP requires an overriding method to pass each parameter the same way as the parent: this is a fatal error.")
                .with_help(format!("Pass `{param_name}` {parent_passing}, as the parent method does.")),
            );
        }
        SignatureCompatibilityIssue::ReturnByReferenceMismatch => {
            context.collector.report_with_code(
                IssueCode::IncompatibleReturnType,
                Issue::error(format!(
                    "`{child_name}::{method_name}()` returns by value but parent `{parent_name}::{method_name}()` returns by reference"
                ))
                .with_annotation(Annotation::primary(primary_span).with_message("Returns by value here"))
                .with_annotation(Annotation::secondary(parent_class_span).with_message(format!(
                    "Parent method `{parent_name}::{method_name}()` returns by reference"
                )))
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("PHP requires an override of a method that returns by reference to return by reference too: this is a fatal error.")
                .with_help("Declare the method with `&`, as the parent method does."),
            );
        }
        SignatureCompatibilityIssue::IncompatibleReturnType { child_type, parent_type } => {
            context.collector.report_with_code(
                IssueCode::IncompatibleReturnType,
                Issue::error(format!(
                    "Return type `{child_type}` of `{child_name}::{method_name}()` is incompatible with parent return type `{parent_type}` of `{parent_name}::{method_name}()`"
                ))
                .with_annotation(
                    Annotation::primary(primary_span)
                        .with_message(format!("Returns type `{child_type}` but parent expects `{parent_type}`")),
                )
                .with_annotation(Annotation::secondary(parent_class_span).with_message(format!(
                    "Parent method `{parent_name}::{method_name}()` return type defined here"
                )))
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("Return types must be covariant: child must return equal or narrower types than parent.")
                .with_help("Change the return type to be compatible with the parent method."),
            );
        }
        SignatureCompatibilityIssue::IncompatibleThrowType { child_type, parent_type, child_is_implicit } => {
            let child_contract = if child_is_implicit { "Implicit throw type" } else { "Throw type" };
            let child_explanation = if child_is_implicit {
                "Without an `@throws` tag, this method may throw any `Throwable`"
            } else {
                "This method declares a throw type broader than its parent contract"
            };

            context.collector.report_with_code(
                IssueCode::IncompatibleThrowType,
                Issue::error(format!(
                    "{child_contract} `{child_type}` of `{child_name}::{method_name}()` is incompatible with parent throw type `{parent_type}` of `{parent_name}::{method_name}()`"
                ))
                .with_annotation(Annotation::primary(primary_span).with_message(child_explanation))
                .with_annotation(Annotation::secondary(parent_class_span).with_message(format!(
                    "Parent throw contract is declared by `{parent_name}::{method_name}()`"
                )))
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("Throw types must be covariant: an overriding method can declare only exception types compatible with the parent method's throw contract.")
                .with_help(format!(
                    "Declare a throw type compatible with `{parent_type}`, or use `@throws void` if `{child_name}::{method_name}()` does not throw."
                )),
            );
        }
        SignatureCompatibilityIssue::MissingReturnTypeDeclaration { parent_type } => {
            context.collector.report_with_code(
                IssueCode::IncompatibleReturnType,
                Issue::error(format!(
                    "`{child_name}::{method_name}()` must declare a return type compatible with `{parent_type}` declared by `{parent_name}::{method_name}()`"
                ))
                .with_annotation(Annotation::primary(primary_span).with_message(format!(
                    "This method has no return type declaration, but the parent declares `{parent_type}`"
                )))
                .with_annotation(Annotation::secondary(parent_class_span).with_message(format!(
                    "Parent method `{parent_name}::{method_name}()` return type declared here"
                )))
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("PHP requires an overriding method to declare a return type when the overridden method declares one.")
                .with_help(format!("Add a return type declaration compatible with `{parent_type}`.")),
            );
        }
        SignatureCompatibilityIssue::ParameterNameMismatch {
            parameter_index,
            child_name: child_param_name,
            parent_name: parent_param_name,
        } => {
            context.collector.report_with_code(
                IssueCode::IncompatibleParameterName,
                Issue::warning(format!(
                    "Parameter #{} of `{}::{}()` is named `{}` but parent `{}::{}()` names it `{}`",
                    parameter_index + 1,
                    child_name,
                    method_name,
                    child_param_name,
                    parent_name,
                    method_name,
                    parent_param_name
                ))
                .with_annotation(Annotation::primary(primary_span).with_message(format!(
                    "Parameter named `{child_param_name}` but parent uses `{parent_param_name}`",
                )))
                .with_annotation(Annotation::secondary(parent_class_span).with_message(format!(
                    "Parent method `{parent_name}::{method_name}()` parameter `{parent_param_name}` defined here",
                )))
                .with_annotation(
                    Annotation::secondary(child_class_span).with_message(format!("In class `{child_name}`")),
                )
                .with_note("Parameter name changes can break code using named arguments.")
                .with_help(format!(
                    "Consider renaming the parameter to `{parent_param_name}` to match the parent method."
                )),
            );
        }
    }
}

/// Reports undefined type references in the `@method`, `@property` and `@mixin`
/// tags of a class-like docblock.
///
/// The members these tags declare have no CST of their own, so they are never
/// visited by the analyzers that perform this check for real methods and
/// properties.
fn check_docblock_declared_members<A>(
    context: &mut Context<'_, '_, A>,
    class_like_metadata: &ClassLikeMetadata,
    declaration_span: Span,
) where
    A: Arena,
{
    for alias in class_like_metadata.type_aliases.values() {
        check_template_arguments(context, TypeRef::Union(&alias.type_union), alias.span);
    }

    for pseudo_method_name in &class_like_metadata.pseudo_methods {
        let Some(metadata) = context.codebase.function_likes.get(&(class_like_metadata.name, *pseudo_method_name))
        else {
            continue;
        };

        if let Some(return_type) = &metadata.return_type_metadata {
            check_type_metadata(context, return_type);
        }

        for parameter in &metadata.parameters {
            if let Some(parameter_type) = &parameter.type_declaration_metadata {
                check_type_metadata(context, parameter_type);
            }
        }
    }

    for (property_name, property_metadata) in &class_like_metadata.magic_properties {
        if class_like_metadata.magic_property_ids.get(property_name) != Some(&class_like_metadata.name) {
            continue;
        }

        for type_metadata in
            [&property_metadata.type_metadata, &property_metadata.write_type_metadata].into_iter().flatten()
        {
            check_type_metadata(context, type_metadata);
        }
    }

    // Unlike the tags above, mixins are merged into every subclass, so report only
    // the ones coming from this class-like's own docblock.
    let docblocks: Vec<Span> =
        PrecedingDocblocks::new(context.comments, declaration_span.start.offset).map(|trivia| trivia.span).collect();

    for mixin in &class_like_metadata.mixins {
        if docblocks.iter().any(|docblock| docblock.contains(&mixin.span)) {
            check_type_metadata(context, mixin);
        }
    }
}

#[allow(clippy::similar_names)]
fn check_class_like_properties<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
) where
    A: Arena,
{
    if class_like_metadata.kind.is_enum() {
        return;
    }

    // Check properties declared directly in this class against parent classes
    for (property_name, property_metadata) in &class_like_metadata.properties {
        // Only check properties declared in this class, not inherited ones
        let Some(declaring_fqcn) = class_like_metadata.declaring_property_ids.get(property_name) else {
            continue;
        };

        if declaring_fqcn != &class_like_metadata.name {
            // Property is inherited, not declared in this class
            continue;
        }

        if let (Some(effective), Some(native)) =
            (&property_metadata.type_metadata, &property_metadata.type_declaration_metadata)
            && effective.from_docblock
        {
            let expansion_options =
                TypeExpansionOptions { self_class: Some(class_like_metadata.original_name), ..Default::default() };
            let mut effective_type = effective.type_union.clone();
            expand_union(context.codebase, &mut effective_type, &expansion_options);
            let mut native_type = native.type_union.clone();
            expand_union(context.codebase, &mut native_type, &expansion_options);

            if !effective_type.any_child_node(|node| matches!(node, TypeRef::Atomic(TAtomic::Reference(_))))
                && !union_comparator::is_contained_by_with_erased_template_arguments(
                    context.codebase,
                    &effective_type,
                    &native_type,
                    &mut ComparisonResult::default(),
                )
            {
                let docblock_type_str = effective_type.get_id();
                let native_type_str = native.type_union.get_id();
                let class_name = class_like_metadata.original_name;

                context.collector.report_with_code(
                    IssueCode::DocblockTypeMismatch,
                    Issue::error(format!(
                        "Docblock type `{docblock_type_str}` for property `{class_name}::{property_name}` is incompatible with native type `{native_type_str}`."
                    ))
                    .with_annotation(Annotation::primary(native.span).with_message(format!("Native type is `{native_type_str}`...")))
                    .with_annotation(
                        Annotation::secondary(effective.span).with_message(format!("...but docblock declares `{docblock_type_str}`")),
                    )
                    .with_note("The docblock type must be compatible with the native type declaration.")
                    .with_help(format!(
                        "Either change the docblock type to match `{native_type_str}`, or update the native type to be compatible with `{docblock_type_str}`."
                    )),
                );
            }
        }

        // Validate set hook parameter type is supertype of property type
        if let Some(set_hook) = property_metadata.hooks.get(&word("set"))
            && let Some(param) = &set_hook.parameter
            && let Some(param_type) = param.type_declaration_metadata.as_ref()
            && let Some(property_type) = property_metadata.type_metadata.as_ref()
        {
            // The set hook parameter type must contain the property type (contravariance)
            // i.e., any value assignable to the property type should be accepted by the hook
            if !is_type_compatible(context.codebase, &property_type.type_union, &param_type.type_union) {
                let property_type_id = property_type.type_union.get_id();
                let param_type_id = param_type.type_union.get_id();
                let class_name = class_like_metadata.original_name;

                context.collector.report_with_code(
                    IssueCode::IncompatiblePropertyHookParameterType,
                    Issue::error(format!(
                        "Set hook parameter type `{param_type_id}` for property `{class_name}::{property_name}` is incompatible with property type `{property_type_id}`."
                    ))
                    .with_annotation(
                        Annotation::primary(param_type.span)
                            .with_message(format!("This type `{param_type_id}` does not accept all values of type `{property_type_id}`")),
                    )
                    .with_annotation(
                        Annotation::secondary(property_type.span)
                            .with_message(format!("Property is declared with type `{property_type_id}`")),
                    )
                    .with_note("The set hook parameter type must be equal to or wider than the property type (contravariance).")
                    .with_help(format!("Change the set hook parameter type to `{property_type_id}` or a wider type that contains `{property_type_id}`.")),
                );
            }
        }

        // A `@param` docblock type refines the native set hook parameter type, so it must fit inside it.
        if let Some(set_hook) = property_metadata.hooks.get(&word("set"))
            && let Some(param) = &set_hook.parameter
            && let Some(native_type) = param.type_declaration_metadata.as_ref()
            && let Some(effective_type) = param.type_metadata.as_ref()
            && effective_type.from_docblock
            && !is_type_compatible(context.codebase, &effective_type.type_union, &native_type.type_union)
        {
            let native_type_str = native_type.type_union.get_id();
            let docblock_type_str = effective_type.type_union.get_id();

            context.collector.report_with_code(
                    IssueCode::DocblockTypeMismatch,
                    Issue::error(format!(
                        "Docblock type `{docblock_type_str}` is incompatible with native parameter type `{native_type_str}`."
                    ))
                    .with_annotation(
                        Annotation::primary(effective_type.span)
                            .with_message(format!("Docblock type `{docblock_type_str}` does not fit native type `{native_type_str}`")),
                    )
                    .with_note(
                        "The @param docblock type refines the native type, so it must be the same type or a narrower one.",
                    )
                    .with_help(format!(
                        "Change the docblock type to `{native_type_str}` or a narrower type.",
                    )),
                );
        }

        // Check each parent class for this property
        for parent_fqcn in &class_like_metadata.all_parent_classes {
            let Some(parent_metadata) = context.codebase.get_class_like_by_name(*parent_fqcn) else {
                continue;
            };

            let Some(parent_property) = parent_metadata.properties.get(property_name) else {
                continue;
            };

            if parent_property.read_visibility.is_private() && parent_property.write_visibility.is_private() {
                continue;
            }

            let property_span = property_metadata.name_span.unwrap_or(class_like_metadata.span);
            let parent_property_span = parent_property.name_span.unwrap_or(parent_metadata.span);
            let declaring_class_name = class_like_metadata.original_name;
            let parent_class_name = parent_metadata.original_name;

            let is_implicitly_final =
                !parent_property.flags.is_final() && parent_property.write_visibility.is_private();

            if parent_property.flags.is_final() || is_implicitly_final {
                let (parent_message, note, modifier) = if is_implicitly_final {
                    (
                        format!("Property `{parent_class_name}::{property_name}` is declared with `private(set)`"),
                        "A `private(set)` property is implicitly final and cannot be overridden in child classes.",
                        "the `private(set)` modifier",
                    )
                } else {
                    (
                        format!("Property `{parent_class_name}::{property_name}` is declared as final"),
                        "Final properties cannot be overridden in child classes.",
                        "the final modifier",
                    )
                };

                context.collector.report_with_code(
                    IssueCode::OverrideFinalProperty,
                    Issue::error(format!(
                        "Cannot override final property `{parent_class_name}::{property_name}`."
                    ))
                    .with_annotation(
                        Annotation::primary(property_span)
                            .with_message("Attempting to override final property here"),
                    )
                    .with_annotation(Annotation::secondary(parent_property_span).with_message(parent_message))
                    .with_note(note)
                    .with_help(format!(
                        "Remove the property `{property_name}` from `{declaring_class_name}`, or remove {modifier} from the parent property.",
                    )),
                );
            }

            for (hook_name, child_hook) in &property_metadata.hooks {
                if let Some(parent_hook) = parent_property.hooks.get(hook_name)
                    && parent_hook.flags.is_final()
                {
                    context.collector.report_with_code(
                            IssueCode::OverrideFinalPropertyHook,
                            Issue::error(format!(
                                "Cannot override final property hook `{parent_class_name}::{property_name}::{hook_name}()`."
                            ))
                            .with_annotation(
                                Annotation::primary(child_hook.span)
                                    .with_message("Attempting to override final hook here"),
                            )
                            .with_annotation(
                                Annotation::secondary(parent_hook.span)
                                    .with_message(format!("Hook `{parent_class_name}::{property_name}::{hook_name}()` is declared as final")),
                            )
                            .with_note("Final property hooks cannot be overridden in child classes.")
                            .with_help(format!(
                                "Remove the `{hook_name}` hook from `{declaring_class_name}::{property_name}`, or remove the final modifier from the parent hook.",
                            )),
                        );
                }
            }

            // Backed property with by-ref get + set hook is invalid
            if parent_property.hooks.is_empty()
                && let Some(get_hook) = property_metadata.hooks.get(&word("get"))
                && get_hook.returns_by_ref
                && property_metadata.hooks.contains_key(&word("set"))
            {
                context.collector.report_with_code(
                    IssueCode::BackedPropertyReferenceHook,
                    Issue::error(format!(
                        "Get hook of backed property `{declaring_class_name}::{property_name}` with set hook may not return by reference."
                    ))
                    .with_annotation(
                        Annotation::primary(get_hook.span)
                            .with_message("This get hook returns by reference"),
                    )
                    .with_annotation(
                        Annotation::secondary(parent_property_span)
                            .with_message(format!("Property `{parent_class_name}::{property_name}` creates a backing store")),
                    )
                    .with_note("A backed property (with backing store) that has a set hook cannot have a by-reference get hook.")
                    .with_help("Remove the `&` from the get hook declaration, or remove the set hook."),
                );
            }

            if property_metadata.read_visibility > parent_property.read_visibility {
                context.collector.report_with_code(
                        IssueCode::IncompatiblePropertyAccess,
                        Issue::error(format!(
                            "Property `{declaring_class_name}::{property_name}` has a different read access level than `{parent_class_name}::{property_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(property_span)
                                .with_message(format!("This property is declared as `{}`", property_metadata.read_visibility)),
                        )
                        .with_annotation(
                            Annotation::secondary(parent_property_span)
                                .with_message(format!("Parent property is declared as `{}`", parent_property.read_visibility)),
                        )
                        .with_note("The access level of an overridden property must not be more restrictive than the parent property.")
                        .with_help("Adjust the access level of the property in the child class to match or be less restrictive than the parent class."),
                    );
            }

            let parent_is_abstract_get_only = parent_property.hooks.len() == 1
                && parent_property.hooks.get(&word("get")).is_some_and(|hook| hook.is_abstract);

            if !parent_is_abstract_get_only
                && (property_metadata.write_visibility != property_metadata.read_visibility
                    || parent_property.write_visibility != parent_property.read_visibility)
                && property_metadata.write_visibility > parent_property.write_visibility
            {
                context.collector.report_with_code(
                        IssueCode::IncompatiblePropertyAccess,
                        Issue::error(format!(
                            "Property `{declaring_class_name}::{property_name}` has a different write access level than `{parent_class_name}::{property_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(property_span)
                                .with_message(format!("This property is declared as `{}(set)`", property_metadata.write_visibility)),
                        )
                        .with_annotation(
                            Annotation::secondary(parent_property_span)
                                .with_message(format!("Parent property is declared as `{}(set)`", parent_property.write_visibility)),
                        )
                        .with_note("The access level of an overridden property must not be more restrictive than the parent property.")
                        .with_help("Adjust the access level of the property in the child class to match or be less restrictive than the parent class."),
                    );
            }

            // Check static modifier consistency
            if property_metadata.flags.is_static() != parent_property.flags.is_static() {
                let (child_modifier, parent_modifier) = if property_metadata.flags.is_static() {
                    ("static", "non-static")
                } else {
                    ("non-static", "static")
                };

                context.collector.report_with_code(
                        IssueCode::IncompatibleStaticModifier,
                        Issue::error(format!(
                            "Cannot redeclare {parent_modifier} property `{parent_class_name}::{property_name}` as {child_modifier} `{declaring_class_name}::{property_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(property_span)
                                .with_message(format!("This property is declared as `{child_modifier}`")),
                        )
                        .with_annotation(
                            Annotation::secondary(parent_property_span)
                                .with_message(format!("Parent property is declared as `{parent_modifier}`")),
                        )
                        .with_note("Properties must maintain the same static modifier when overriding parent properties.")
                        .with_help(format!("Change this property to be `{parent_modifier}` to match the parent class.")),
                    );
            }

            // Check readonly modifier consistency
            if property_metadata.flags.is_native_readonly() != parent_property.flags.is_native_readonly()
                && !(parent_is_abstract_get_only && property_metadata.flags.is_native_readonly())
            {
                let (child_modifier, parent_modifier) = if property_metadata.flags.is_native_readonly() {
                    ("readonly", "non-readonly")
                } else {
                    ("non-readonly", "readonly")
                };

                context.collector.report_with_code(
                        IssueCode::IncompatibleReadonlyModifier,
                        Issue::error(format!(
                            "Cannot redeclare {parent_modifier} property `{parent_class_name}::{property_name}` as {child_modifier} `{declaring_class_name}::{property_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(property_span)
                                .with_message(format!("This property is declared as `{child_modifier}`")),
                        )
                        .with_annotation(
                            Annotation::secondary(parent_property_span)
                                .with_message(format!("Parent property is declared as `{parent_modifier}`")),
                        )
                        .with_note("Properties must maintain the same readonly modifier when overriding parent properties.")
                        .with_help(format!("Change this property to be `{parent_modifier}` to match the parent class.")),
                    );
            }

            // Determine allowed variance based on parent hooks:
            // - Virtual property with only `get` hook: covariance (declaring narrower than parent)
            //   is safe because consumers only read, so a more specific type upholds the contract.
            // - Virtual property with only `set` hook: contravariance (declaring wider than parent)
            //   is safe because consumers only write, so accepting a wider type upholds the contract.
            // - Otherwise, invariance is required.
            let parent_is_virtual = parent_property.flags.is_virtual_property();
            let parent_has_get_hook = parent_property.hooks.contains_key(&word("get"));
            let parent_has_set_hook = parent_property.hooks.contains_key(&word("set"));
            let parent_only_get = parent_is_virtual && parent_has_get_hook && !parent_has_set_hook;
            let parent_only_set = parent_is_virtual && parent_has_set_hook && !parent_has_get_hook;

            let mut has_type_incompatibility = false;
            match (
                property_metadata.type_declaration_metadata.as_ref(),
                parent_property.type_declaration_metadata.as_ref(),
            ) {
                (Some(declaring_type), Some(parent_type)) => {
                    if is_property_type_variance_invalid(
                        context.codebase,
                        &declaring_type.type_union,
                        &parent_type.type_union,
                        parent_only_get,
                        parent_only_set,
                    ) {
                        has_type_incompatibility = true;

                        let declaring_type_id = declaring_type.type_union.get_id();
                        let parent_type_id = parent_type.type_union.get_id();
                        let property_name = property_metadata.name.0;
                        let class_name = class_like_metadata.original_name;

                        context.collector.report_with_code(
                                IssueCode::IncompatiblePropertyType,
                                Issue::error(format!(
                                    "Property `{class_name}::{property_name}` has an incompatible type declaration."
                                ))
                                .with_annotation(
                                    Annotation::primary(declaring_type.span)
                                        .with_message(format!("This type `{declaring_type_id}` is incompatible with the parent's type.")),
                                )
                                .with_annotation(
                                    Annotation::secondary(parent_type.span)
                                        .with_message(format!("The parent property is defined with type `{parent_type_id}` here.")),
                                )
                                .with_note("PHP requires property types to be invariant, meaning the type declaration in a child class must be exactly the same as in the parent class.")
                                .with_help(format!("Change the type of `{property_name}` to `{parent_type_id}` to match the parent property."))
                            );
                    }
                }
                (Some(declaring_type), None) => {
                    has_type_incompatibility = true;

                    let property_name = property_metadata.name.0;
                    let class_name = class_like_metadata.original_name;

                    let mut issue = Issue::error(format!(
                        "Property `{class_name}::{property_name}` adds a type that is missing on the parent property."
                    ))
                    .with_annotation(
                        Annotation::primary(declaring_type.span)
                            .with_message("This type declaration is not present on the parent property"),
                    );

                    if let Some(parent_property_span) = parent_property.name_span {
                        issue = issue.with_annotation(
                            Annotation::secondary(parent_property_span)
                                .with_message("The parent property is defined here without a type"),
                        );
                    }

                    context.collector.report_with_code(IssueCode::IncompatiblePropertyType, issue
                            .with_note("Adding a type to a property that was untyped in a parent class is an incompatible change.")
                                   .with_help("You can either remove the type from this property or add an identical type to the property in the parent class."));
                }
                (None, Some(parent_type)) => {
                    has_type_incompatibility = true;

                    if let Some(property_span) = property_metadata.name_span {
                        let property_name = property_metadata.name.0;
                        let class_name = class_like_metadata.original_name;
                        let parent_type_id = parent_type.type_union.get_id();

                        context.collector.report_with_code(
                                IssueCode::IncompatiblePropertyType,
                                Issue::error(format!(
                                    "Property `{class_name}::{property_name}` is missing the type declaration from its parent."
                                ))
                                .with_annotation(
                                    Annotation::primary(property_span)
                                        .with_message("This property declaration is missing a type"),
                                )
                                .with_annotation(
                                    Annotation::secondary(parent_type.span)
                                        .with_message(format!("The parent property is defined with type `{parent_type_id}` here")),
                                )
                                .with_note("Removing a type from a property that was typed in a parent class is an incompatible change.")
                                .with_help(format!("Add the type declaration `{parent_type_id}` to this property to match the parent definition."))
                            );
                    }
                }
                (None, None) => {
                    // no type declaration, nothing to check
                }
            }

            let localized_parent_type = parent_property.type_metadata.as_ref().map(|parent_type| {
                localize_parent_type(
                    context.codebase,
                    class_like_metadata,
                    parent_metadata.name,
                    &parent_type.type_union,
                )
            });

            if !has_type_incompatibility
                && let Some(declaring_type) = &property_metadata.type_metadata
                && declaring_type.from_docblock
                && !declaring_type.inferred
                && let Some(parent_type) = &parent_property.type_metadata
                && let Some(localized_parent_type) = &localized_parent_type
                && is_property_type_variance_invalid(
                    context.codebase,
                    &declaring_type.type_union,
                    localized_parent_type,
                    parent_only_get,
                    parent_only_set,
                )
            {
                let declaring_type_id = declaring_type.type_union.get_id();
                let parent_type_id = localized_parent_type.get_id();
                let property_name = property_metadata.name.0;
                let class_name = class_like_metadata.original_name;

                context.collector.report_with_code(
                        IssueCode::IncompatiblePropertyType,
                        Issue::error(format!(
                            "Property `{class_name}::{property_name}` has an incompatible type declaration from docblock."
                        ))
                        .with_annotation(
                            Annotation::primary(declaring_type.span)
                                .with_message(format!("This type `{declaring_type_id}` is incompatible with the parent's type.")),
                        )
                        .with_annotation(
                            Annotation::secondary(parent_type.span)
                                .with_message(format!("The parent property is defined with type `{parent_type_id}` here.")),
                        )
                        .with_note("PHP requires property types to be invariant, meaning the type declaration in a child class must be exactly the same as in the parent class.")
                        .with_help(format!("Change the type of `{property_name}` to `{parent_type_id}` to match the parent property.")),
                    );
            }
        }

        // Check interface hook by-ref signature compatibility
        for interface_fqcn in &class_like_metadata.all_parent_interfaces {
            let Some(interface_metadata) = context.codebase.get_class_like_by_name(*interface_fqcn) else {
                continue;
            };

            let Some(interface_property) = interface_metadata.properties.get(property_name) else {
                continue;
            };

            for (hook_name, interface_hook) in &interface_property.hooks {
                if !interface_hook.returns_by_ref {
                    continue;
                }

                let Some(impl_hook) = property_metadata.hooks.get(hook_name) else {
                    continue;
                };

                if impl_hook.returns_by_ref {
                    continue;
                }

                let declaring_class_name = class_like_metadata.original_name;
                let interface_name = interface_metadata.original_name;

                context.collector.report_with_code(
                    IssueCode::IncompatiblePropertyHookSignature,
                    Issue::error(format!(
                        "Declaration of `{declaring_class_name}::{property_name}::{hook_name}()` must be compatible with `& {interface_name}::{property_name}::{hook_name}()`."
                    ))
                    .with_annotation(
                        Annotation::primary(impl_hook.span)
                            .with_message("This hook does not return by reference"),
                    )
                    .with_annotation(
                        Annotation::secondary(interface_hook.span)
                            .with_message(format!("Interface `{interface_name}` requires this hook to return by reference")),
                    )
                    .with_note("When an interface declares a by-reference hook (`&get`), the implementing class must also return by reference.")
                    .with_help(format!("Add `&` to the `{hook_name}` hook declaration: `&{hook_name} => ...`")),
                );
            }
        }
    }
}

fn check_ambiguous_inherited_constants<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    extends_ast: Option<&Extends<'arena>>,
    implements_ast: Option<&Implements<'arena>>,
    members: &[ClassLikeMember<'arena>],
) where
    A: Arena,
{
    let codebase = context.codebase;
    let interface_names = if class_like_metadata.kind.is_interface() {
        extends_ast.map(|e| &e.types)
    } else {
        implements_ast.map(|i| &i.types)
    };
    let parent = class_like_metadata.direct_parent_class.and_then(|name| codebase.get_class_like_by_name(name));
    let interfaces = interface_names
        .into_iter()
        .flatten()
        .filter_map(|name| codebase.get_class_like(context.resolved_names.get(name)))
        .filter(|metadata| metadata.kind.is_interface());

    let declared: Vec<Word> = members
        .iter()
        .filter_map(|member| if let ClassLikeMember::Constant(constant) = member { Some(constant) } else { None })
        .flat_map(|constant| constant.items.iter().map(|item| word(item.name.value)))
        .collect();

    let mut inherited: HashMap<Word, (&ClassLikeMetadata, Span)> = HashMap::default();
    let mut conflicts: Vec<(Word, &ClassLikeMetadata, Span, &ClassLikeMetadata, Span)> = Vec::new();
    for source in parent.into_iter().chain(interfaces) {
        for (name, constant) in &source.constants {
            if constant.visibility == Visibility::Private
                || declared.contains(name)
                || class_like_metadata.trait_constant_ids.contains_key(name)
                || class_like_metadata.enum_cases.contains_key(name)
            {
                continue;
            }

            let (first_source, first_span) = *inherited.entry(*name).or_insert((source, constant.span));
            if first_span != constant.span && !conflicts.iter().any(|(conflict, ..)| conflict == name) {
                conflicts.push((*name, first_source, first_span, source, constant.span));
            }
        }
    }

    let kind = class_like_metadata.kind.as_str();
    let kind = format!("{}{}", kind[..1].to_ascii_uppercase(), &kind[1..]);
    let class_name = class_like_metadata.original_name;
    for (name, first_source, first_span, second_source, second_span) in conflicts {
        let first = first_source.original_name;
        let second = second_source.original_name;

        context.collector.report_with_code(
            IssueCode::AmbiguousConstantInheritance,
            Issue::error(format!(
                "{kind} `{class_name}` inherits two different constants named `{name}`, through `{first}` and `{second}`."
            ))
            .with_annotation(
                Annotation::primary(class_like_metadata.name_span.unwrap_or(class_like_metadata.span))
                    .with_message("PHP stops with a fatal error when it loads this class-like"),
            )
            .with_annotation(Annotation::secondary(first_span).with_message(format!("Inherited through `{first}`")))
            .with_annotation(Annotation::secondary(second_span).with_message(format!("Inherited through `{second}`")))
            .with_help(format!("Declare `{name}` in `{class_name}` to override both, or stop inheriting one of them.")),
        );
    }
}

fn check_class_like_constants<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    members: &[ClassLikeMember<'arena>],
) where
    A: Arena,
{
    for member in members {
        let ClassLikeMember::Constant(constant) = member else {
            continue;
        };

        for item in &constant.items {
            let constant_name = word(item.name.value);

            let Some(trait_fqcn) = class_like_metadata.trait_constant_ids.get(&constant_name) else {
                continue;
            };

            let Some(trait_metadata) = context.codebase.get_class_like_by_name(*trait_fqcn) else {
                continue;
            };

            let Some(trait_constant) = trait_metadata.constants.get(&constant_name) else {
                continue;
            };
            let Some(class_constant) = class_like_metadata.constants.get(&constant_name) else {
                continue;
            };

            let value_in_class = |constant: &ClassLikeConstantMetadata| {
                let mut value = constant.inferred_type.clone()?;
                expand_union(
                    context.codebase,
                    &mut value,
                    &TypeExpansionOptions { self_class: Some(class_like_metadata.original_name), ..Default::default() },
                );

                Some(value)
            };
            let value_matches = trait_constant.inferred_type == class_constant.inferred_type
                || value_in_class(trait_constant) == value_in_class(class_constant);
            let visibility_matches = trait_constant.visibility == class_constant.visibility;
            let finality_matches = trait_constant.flags.is_final() == class_constant.flags.is_final();

            if value_matches && visibility_matches && finality_matches {
                continue;
            }

            let class_name = class_like_metadata.original_name;
            let trait_name = trait_metadata.original_name;

            if !value_matches && visibility_matches && finality_matches {
                context.collector.report_with_code(
                    IssueCode::TraitConstantOverride,
                    Issue::error(format!(
                        "Class `{class_name}` cannot override constant `{constant_name}` from trait `{trait_name}` with a different value."
                    ))
                    .with_annotation(
                        Annotation::primary(item.name.span())
                            .with_message(format!("This constant has a different value than in trait `{trait_name}`")),
                    )
                    .with_note("PHP does not allow a class to override constants from traits it directly uses with a different value.")
                    .with_note(format!("Trait `{trait_name}` declares constant `{constant_name}`, which is inherited by `{class_name}`."))
                    .with_help(format!("Either use the same value as in the trait, remove the constant declaration from `{class_name}`, or remove the `use {trait_name}` statement.")),
                );
            } else {
                let mut conflicts = Vec::new();
                if !value_matches {
                    conflicts.push("value");
                }
                if !visibility_matches {
                    conflicts.push("visibility");
                }
                if !finality_matches {
                    conflicts.push("finality");
                }
                let conflicts_str = conflicts.join(", ");

                context.collector.report_with_code(
                    IssueCode::IncompatibleConstantOverride,
                    Issue::error(format!(
                        "{class_name} and {trait_name} define the same constant ({constant_name}) in the composition of {class_name}. However, the definition differs and is considered incompatible."
                    ))
                    .with_annotation(
                        Annotation::primary(item.name.span())
                            .with_message(format!("This constant differs from trait definition ({conflicts_str} differ)")),
                    )
                    .with_note(format!("Trait `{trait_name}` declares constant `{constant_name}`, which is inherited by `{class_name}`."))
                    .with_note("PHP requires that constants from traits match exactly in value, visibility, and finality when redeclared.")
                    .with_help(format!("Either match the trait's definition exactly, remove the constant declaration from `{class_name}`, or remove the `use {trait_name}` statement.")),
                );
            }
        }
    }

    for member in members {
        let ClassLikeMember::Constant(constant) = member else {
            continue;
        };

        for item in &constant.items {
            let constant_name = word(item.name.value);

            let Some(child_constant) = class_like_metadata.constants.get(&constant_name) else {
                continue;
            };

            for parent_fqcn in &class_like_metadata.all_parent_classes {
                let Some(parent_metadata) = context.codebase.get_class_like_by_name(*parent_fqcn) else {
                    continue;
                };

                let Some(parent_constant) =
                    parent_metadata.constants.get(&constant_name).filter(|constant| !constant.visibility.is_private())
                else {
                    continue;
                };

                if parent_constant.flags.is_final() {
                    let child_span = item.name.span();
                    let parent_span = parent_constant.span;
                    let class_name = class_like_metadata.original_name;
                    let parent_class_name = parent_metadata.original_name;

                    context.collector.report_with_code(
                        IssueCode::OverrideFinalConstant,
                        Issue::error(format!(
                            "Class `{class_name}` cannot override final constant `{constant_name}` from parent class `{parent_class_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(child_span)
                                .with_message("This constant attempts to override a final constant"),
                        )
                        .with_annotation(
                            Annotation::secondary(parent_span)
                                .with_message(format!("The constant is declared as final in parent class `{parent_class_name}` here")),
                        )
                        .with_note("PHP 8.1+ allows constants to be marked as final to prevent overriding in child classes.")
                        .with_help(format!("Remove this constant declaration from `{class_name}` or remove the final modifier from the parent constant.")),
                    );
                }

                if child_constant.visibility > parent_constant.visibility {
                    let child_span = item.name.span();
                    let parent_span = parent_constant.span;
                    let class_name = class_like_metadata.original_name;
                    let parent_class_name = parent_metadata.original_name;
                    let child_visibility = child_constant.visibility;
                    let parent_visibility = parent_constant.visibility;

                    context.collector.report_with_code(
                        IssueCode::IncompatibleConstantAccess,
                        Issue::error(format!(
                            "Constant `{class_name}::{constant_name}` has narrower visibility than parent constant."
                        ))
                        .with_annotation(
                            Annotation::primary(child_span)
                                .with_message(format!("This constant is declared as `{child_visibility}`, which is narrower than the parent's `{parent_visibility}`")),
                        )
                        .with_annotation(
                            Annotation::secondary(parent_span)
                                .with_message(format!("Parent constant is declared as `{parent_visibility}` in `{parent_class_name}` here")),
                        )
                        .with_note("PHP requires that overriding constants maintain or widen visibility (public → protected → private).")
                        .with_help(format!("Change the visibility of `{constant_name}` to at least `{parent_visibility}` to match the parent constant.")),
                    );
                }

                let Some(parent_type) = &parent_constant.type_declaration else {
                    continue;
                };

                let Some(child_type) = &child_constant.type_declaration else {
                    report_untyped_constant_override(
                        context,
                        class_like_metadata.original_name,
                        constant_name,
                        item.name.span(),
                        parent_metadata.original_name,
                        parent_type,
                    );

                    continue;
                };

                if is_type_compatible(context.codebase, &child_type.type_union, &parent_type.type_union) {
                    continue;
                }
                let child_type_id = child_type.type_union.get_id();
                let parent_type_id = parent_type.type_union.get_id();
                let class_name = class_like_metadata.original_name;
                let parent_class_name = parent_metadata.original_name;

                context.collector.report_with_code(
                    IssueCode::IncompatibleConstantType,
                    Issue::error(format!(
                        "Constant `{class_name}::{constant_name}` has an incompatible type declaration."
                    ))
                    .with_annotation(
                        Annotation::primary(child_type.span)
                            .with_message(format!("This type `{child_type_id}` is not compatible with the parent's type")),
                    )
                    .with_annotation(
                        Annotation::secondary(parent_type.span)
                            .with_message(format!("The parent constant is defined with type `{parent_type_id}` in `{parent_class_name}` here")),
                    )
                    .with_note("PHP 8.3+ allows typed constants with covariance, meaning the child type must be a subtype of the parent type.")
                    .with_help(format!("Change the type of `{constant_name}` to be compatible with `{parent_type_id}`.")),
                );
            }
        }
    }

    for member in members {
        let ClassLikeMember::Constant(constant) = member else {
            continue;
        };

        for item in &constant.items {
            let constant_name = word(item.name.value);

            let Some(child_constant) = class_like_metadata.constants.get(&constant_name) else {
                continue;
            };

            let codebase = context.codebase;
            let has_final_constant = |fqcn: &Word| {
                codebase.get_class_like_by_name(*fqcn).is_some_and(|metadata| {
                    metadata.constants.get(&constant_name).is_some_and(|constant| constant.flags.is_final())
                })
            };

            for interface_fqcn in &class_like_metadata.all_parent_interfaces {
                let Some(interface_metadata) = context.codebase.get_class_like_by_name(*interface_fqcn) else {
                    continue;
                };

                let Some(interface_constant) = interface_metadata.constants.get(&constant_name) else {
                    continue;
                };

                if interface_constant.flags.is_final()
                    && !class_like_metadata.kind.is_trait()
                    && !interface_metadata.all_parent_interfaces.iter().any(has_final_constant)
                    && !class_like_metadata.all_parent_classes.iter().any(has_final_constant)
                {
                    let child_span = item.name.span();
                    let interface_span = interface_constant.span;
                    let class_name = class_like_metadata.original_name;
                    let interface_name = interface_metadata.original_name;

                    context.collector.report_with_code(
                        IssueCode::OverrideFinalConstant,
                        Issue::error(format!(
                            "Constant `{class_name}::{constant_name}` cannot override final constant `{interface_name}::{constant_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(child_span)
                                .with_message("This constant attempts to override a final constant"),
                        )
                        .with_annotation(
                            Annotation::secondary(interface_span)
                                .with_message(format!("The constant is declared as final in interface `{interface_name}` here")),
                        )
                        .with_note("PHP 8.1+ allows interface constants to be marked as final to prevent overriding in implementing classes and extending interfaces.")
                        .with_help(format!("Remove this constant declaration from `{class_name}` or remove the final modifier from the interface constant.")),
                    );
                }

                if child_constant.visibility != Visibility::Public {
                    let child_span = item.name.span();
                    let interface_span = interface_constant.span;
                    let class_name = class_like_metadata.original_name;
                    let interface_name = interface_metadata.original_name;
                    let child_visibility = child_constant.visibility;

                    context.collector.report_with_code(
                        IssueCode::IncompatibleConstantVisibility,
                        Issue::error(format!(
                            "Constant `{class_name}::{constant_name}` must be public to implement interface `{interface_name}`."
                        ))
                        .with_annotation(
                            Annotation::primary(child_span)
                                .with_message(format!("This constant is declared as `{child_visibility}`, but must be `public`")),
                        )
                        .with_annotation(
                            Annotation::secondary(interface_span)
                                .with_message(format!("Interface constant is declared in `{interface_name}` here")),
                        )
                        .with_note("All interface constants are implicitly public and implementing classes must maintain public visibility.")
                        .with_help(format!("Change the visibility of `{constant_name}` to `public`.")),
                    );
                }

                if child_constant.type_declaration.is_none()
                    && let Some(interface_type) = &interface_constant.type_declaration
                {
                    report_untyped_constant_override(
                        context,
                        class_like_metadata.original_name,
                        constant_name,
                        item.name.span(),
                        interface_metadata.original_name,
                        interface_type,
                    );
                }

                if let (Some(child_type), Some(interface_type)) =
                    (&child_constant.type_declaration, &interface_constant.type_declaration)
                    && !is_type_compatible(context.codebase, &child_type.type_union, &interface_type.type_union)
                {
                    let child_type_id = child_type.type_union.get_id();
                    let interface_type_id = interface_type.type_union.get_id();
                    let class_name = class_like_metadata.original_name;
                    let interface_name = interface_metadata.original_name;

                    context.collector.report_with_code(
                            IssueCode::IncompatibleConstantType,
                            Issue::error(format!(
                                "Constant `{class_name}::{constant_name}` has an incompatible type declaration."
                            ))
                            .with_annotation(
                                Annotation::primary(child_type.span)
                                    .with_message(format!("This type `{child_type_id}` is not compatible with the interface's type")),
                            )
                            .with_annotation(
                                Annotation::secondary(interface_type.span)
                                    .with_message(format!("The interface constant is defined with type `{interface_type_id}` in `{interface_name}` here")),
                            )
                            .with_note("Constants implementing interface constants must have compatible types (covariance allowed).")
                            .with_help(format!("Change the type of `{constant_name}` to be compatible with `{interface_type_id}`.")),
                        );
                }
            }
        }
    }

    if !class_like_metadata.kind.is_enum() {
        return;
    }

    for member in members {
        let ClassLikeMember::EnumCase(case) = member else {
            continue;
        };

        let case_span = case.item.name().span();
        let case_name = word(case.item.name().value);
        let class_name = class_like_metadata.original_name;
        let mut checked_spans = Vec::new();

        for interface_fqcn in &class_like_metadata.all_parent_interfaces {
            let Some(interface_metadata) = context.codebase.get_class_like_by_name(*interface_fqcn) else {
                continue;
            };

            let Some(interface_constant) = interface_metadata.constants.get(&case_name) else {
                continue;
            };

            if checked_spans.contains(&interface_constant.span) {
                continue;
            }

            checked_spans.push(interface_constant.span);
            let interface_name = interface_metadata.original_name;

            if interface_constant.flags.is_final() {
                context.collector.report_with_code(
                    IssueCode::OverrideFinalConstant,
                    Issue::error(format!(
                        "Enum case `{class_name}::{case_name}` cannot override final constant `{interface_name}::{case_name}`."
                    ))
                    .with_annotation(Annotation::primary(case_span).with_message("This case overrides a final constant"))
                    .with_annotation(
                        Annotation::secondary(interface_constant.span)
                            .with_message(format!("The constant is declared as final in interface `{interface_name}` here")),
                    )
                    .with_help(format!("Rename the case or remove the final modifier from `{interface_name}::{case_name}`.")),
                );
            }

            let Some(interface_type) = &interface_constant.type_declaration else {
                continue;
            };

            let case_type = TUnion::from_atomic(TAtomic::Object(TObject::Enum(TEnum::new_case(class_name, case_name))));
            if is_type_compatible(context.codebase, &case_type, &interface_type.type_union) {
                continue;
            }

            let interface_type_id = interface_type.type_union.get_id();
            context.collector.report_with_code(
                IssueCode::IncompatibleConstantType,
                Issue::error(format!(
                    "Enum case `{class_name}::{case_name}` is not compatible with type `{interface_type_id}` of constant `{interface_name}::{case_name}`."
                ))
                .with_annotation(Annotation::primary(case_span).with_message(format!("This case is a `{class_name}`")))
                .with_annotation(
                    Annotation::secondary(interface_type.span)
                        .with_message(format!("The interface constant is declared as `{interface_type_id}` here")),
                )
                .with_help(format!("Rename the case or widen the type of `{interface_name}::{case_name}`.")),
            );
        }
    }
}

/// Check that a readonly class does not use traits with non-readonly properties.
///
/// In PHP, a readonly class can only use traits where all properties are declared readonly.
/// Using a trait with non-readonly properties in a readonly class causes a fatal error.
fn check_readonly_class_trait_properties<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    members: &[ClassLikeMember<'arena>],
) where
    A: Arena,
{
    if !class_like_metadata.flags.is_readonly() {
        return;
    }

    for member in members {
        if let ClassLikeMember::TraitUse(trait_use) = member {
            for trait_name_id in &trait_use.trait_names {
                let (trait_fqcn, _) = context.scope.resolve(NameKind::Default, trait_name_id.value());
                let trait_fqcn = word(&trait_fqcn);

                let Some(trait_metadata) = context.codebase.get_class_like(trait_fqcn.as_ref()) else {
                    continue;
                };

                for (property_name, property) in &trait_metadata.properties {
                    if !property.flags.is_native_readonly() {
                        context.collector.report_with_code(
                            IssueCode::InvalidTraitUse,
                            Issue::error(format!(
                                "Readonly class `{}` cannot use trait `{}` which has non-readonly property `{}`",
                                class_like_metadata.name, trait_fqcn, property_name
                            ))
                            .with_annotation(Annotation::primary(trait_name_id.span()).with_message("Trait used here"))
                            .with_note("All properties in a trait used by a readonly class must be declared readonly.")
                            .with_help(format!(
                                "Add the `readonly` modifier to property `{}` in trait `{}`.",
                                property_name, trait_fqcn
                            )),
                        );
                    }
                }
            }
        }
    }
}

/// A `@method` tag implements nothing: finds the abstract method it hides when no
/// real method implements it.
fn abstract_method_behind_pseudo_method<'ctx>(
    codebase: &'ctx CodebaseMetadata,
    class_like_metadata: &'ctx ClassLikeMetadata,
    method_name: Word,
) -> Option<(&'ctx MethodIdentifier, &'ctx FunctionLikeMetadata)> {
    let mut abstract_method = None;
    for parent_method_id in class_like_metadata.overridden_method_ids.get(&method_name)?.values() {
        let Some(parent_method) = codebase.get_method_by_id(parent_method_id) else {
            continue;
        };

        if parent_method.flags.is_magic_method() {
            continue;
        }

        if parent_method.method_metadata.as_ref().is_some_and(|metadata| metadata.is_abstract) {
            abstract_method.get_or_insert((parent_method_id, parent_method));
        } else {
            return None;
        }
    }

    abstract_method
}

fn check_trait_method_collisions<A>(context: &mut Context<'_, '_, A>, class_like_metadata: &ClassLikeMetadata)
where
    A: Arena,
{
    let mut providers: IndexMap<Word, Vec<(Word, MethodIdentifier)>> = IndexMap::default();
    for trait_name in class_like_metadata.direct_trait_names() {
        let Some(trait_metadata) = context.codebase.get_class_like_by_name(trait_name) else {
            continue;
        };

        for (method_name, declaring_id) in &trait_metadata.declaring_method_ids {
            if class_like_metadata.excludes_trait_method(trait_metadata.name, *method_name, context.codebase)
                || context.codebase.get_method_by_id(declaring_id).is_none_or(|method| {
                    method.flags.is_magic_method()
                        || method.method_metadata.as_ref().is_none_or(|method| method.is_abstract)
                })
            {
                continue;
            }

            providers.entry(*method_name).or_default().push((trait_metadata.original_name, *declaring_id));
        }
    }

    for (method_name, traits) in providers {
        let [(first_trait, first_id), (second_trait, second_id), ..] = traits.as_slice() else {
            continue;
        };

        if first_id == second_id
            || class_like_metadata
                .declaring_method_ids
                .get(&method_name)
                .is_some_and(|declaring| declaring.get_class_name() == class_like_metadata.name)
        {
            continue;
        }

        let method = context.codebase.get_method_by_id(first_id).map_or(method_name, |method| method.original_name);

        context.collector.report_with_code(
            IssueCode::InvalidTraitUse,
            Issue::error(format!(
                "Trait method `{second_trait}::{method}` collides with `{first_trait}::{method}` in `{}`.",
                class_like_metadata.original_name
            ))
            .with_annotation(
                Annotation::primary(class_like_metadata.name_span.unwrap_or(class_like_metadata.span))
                    .with_message(format!("`{method}` comes from both `{first_trait}` and `{second_trait}`")),
            )
            .with_note("PHP refuses to compile a class that gets the same method from two traits.")
            .with_help(format!(
                "Pick one with `{first_trait}::{method} insteadof {second_trait};`, or define `{method}` in the class."
            )),
        );
    }
}

fn check_trait_use_adaptations<A>(
    context: &mut Context<'_, '_, A>,
    class_like_metadata: &ClassLikeMetadata,
    trait_use: &TraitUse<'_>,
) where
    A: Arena,
{
    let TraitUseSpecification::Concrete(specification) = &trait_use.specification else {
        return;
    };

    let used_traits: Vec<Word> = class_like_metadata.direct_trait_names().collect();
    let resolve = |context: &Context<'_, '_, A>, name: &Identifier<'_>| {
        ascii_lowercase_word(&context.scope.resolve(NameKind::Default, name.value()).0)
    };

    let report = |context: &mut Context<'_, '_, A>, span: Span, message: String| {
        context.collector.report_with_code(
            IssueCode::InvalidTraitUse,
            Issue::error(message)
                .with_annotation(Annotation::primary(span).with_message("PHP refuses to compile this adaptation")),
        );
    };

    for adaptation in &specification.adaptations {
        let (trait_names, method_name) = match adaptation {
            TraitUseAdaptation::Precedence(precedence) => (
                std::iter::once(&precedence.method_reference.trait_name)
                    .chain(precedence.trait_names.iter())
                    .collect::<Vec<_>>(),
                &precedence.method_reference.method_name,
            ),
            TraitUseAdaptation::Alias(alias) => match &alias.method_reference {
                TraitUseMethodReference::Absolute(reference) => (vec![&reference.trait_name], &reference.method_name),
                TraitUseMethodReference::Identifier(identifier) => (vec![], identifier),
            },
        };

        let method = ascii_lowercase_word(method_name.value);
        let has_method = |context: &Context<'_, '_, A>, trait_name: Word| {
            context
                .codebase
                .get_class_like_by_name(trait_name)
                .is_none_or(|metadata| metadata.declaring_method_ids.contains_key(&method))
        };

        for trait_name in &trait_names {
            let resolved = resolve(context, trait_name);
            if !used_traits.contains(&resolved) {
                report(
                    context,
                    trait_name.span(),
                    format!(
                        "Trait `{}` is not used by `{}`.",
                        BytesDisplay(trait_name.value()),
                        class_like_metadata.original_name
                    ),
                );
            }
        }

        let exists = match trait_names.first() {
            Some(source) => has_method(context, resolve(context, source)),
            None => used_traits.iter().any(|trait_name| has_method(context, *trait_name)),
        };

        if !exists {
            report(
                context,
                method_name.span(),
                format!("No used trait defines a method `{}`.", BytesDisplay(method_name.value)),
            );
        }
    }
}

fn returns_static(method: &FunctionLikeMetadata) -> bool {
    [&method.return_type_metadata, &method.return_type_declaration_metadata].into_iter().flatten().any(|return_type| {
        return_type.type_union.any_child_node(|node| {
            matches!(node, TypeRef::Atomic(TAtomic::Object(TObject::Named(named_object))) if named_object.is_static)
        })
    })
}

fn report_untyped_constant_override<A>(
    context: &mut Context<'_, '_, A>,
    class_name: Word,
    constant_name: Word,
    constant_span: Span,
    parent_name: Word,
    parent_type: &TypeMetadata,
) where
    A: Arena,
{
    let parent_type_id = parent_type.type_union.get_id();

    context.collector.report_with_code(
        IssueCode::IncompatibleConstantType,
        Issue::error(format!(
            "Constant `{class_name}::{constant_name}` must declare a type compatible with `{parent_type_id}`."
        ))
        .with_annotation(Annotation::primary(constant_span).with_message("This constant has no type declaration"))
        .with_annotation(
            Annotation::secondary(parent_type.span).with_message(format!(
                "`{parent_name}::{constant_name}` is declared with type `{parent_type_id}` here"
            )),
        )
        .with_note("PHP refuses to compile an untyped constant that overrides a typed one.")
        .with_help(format!("Declare `{constant_name}` with the type `{parent_type_id}` or a narrower one.")),
    );
}

#[cfg(test)]
mod tests {
    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = direct_interface_incompatible_parameter_name,
        code = "<?php
            interface Sizer {
                public function getSize(string $document): int;
            }
            class SizerImpl implements Sizer {
                public function getSize(string $file): int { return 100; }
            }
        ",
        issues = [IssueCode::IncompatibleParameterName],
    }

    test_analysis! {
        name = diamond_inheritance_incompatible_parameter_name,
        code = "<?php
            interface Logger {
                public function log(string $message): void;
            }
            interface FileLogger extends Logger {}
            interface DatabaseLogger extends Logger {}
            class CompositeLogger implements FileLogger, DatabaseLogger {
                public function log(string $entry): void {}
            }
        ",
        issues = [IssueCode::IncompatibleParameterName],
    }

    test_analysis! {
        name = indirect_interface_incompatible_parameter_name,
        code = "<?php
            interface Serializer {
                public function serialize(mixed $data): string;
            }
            interface JsonSerializer extends Serializer {}
            class DefaultJsonSerializer implements JsonSerializer {
                public function serialize(mixed $payload): string { return ''; }
            }
        ",
        issues = [IssueCode::IncompatibleParameterName],
    }
}
