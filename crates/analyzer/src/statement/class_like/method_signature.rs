use std::sync::Arc;

use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::expander::expand_union;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_codex::visibility::Visibility;
use mago_word::Word;
use mago_word::word;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureCompatibilityIssue {
    FinalMethodOverride,
    StaticModifierMismatch { child_is_static: bool, parent_is_static: bool },
    VisibilityNarrowed { child_visibility: Visibility, parent_visibility: Visibility },
    ParameterCountMismatch { child_required_count: usize, parent_required_count: usize },
    VariadicParameterDropped,
    IncompatibleParameterType { parameter_index: usize, child_type: Word, parent_type: Word },
    ParameterByReferenceMismatch { parameter_index: usize, child_is_by_reference: bool },
    ReturnByReferenceMismatch,
    IncompatibleReturnType { child_type: Word, parent_type: Word },
    IncompatibleThrowType { child_type: Word, parent_type: Word, child_is_implicit: bool },
    MissingReturnTypeDeclaration { parent_type: Word },
    ParameterNameMismatch { parameter_index: usize, child_name: Word, parent_name: Word },
}

/// Validates that a child method's throw contract is covariant with its parent method.
///
/// Without an effective `@throws` declaration, the contract is `Throwable`. An
/// explicit `@throws void` is represented as an empty throw set. Lexical `self`
/// is already bound to the declaring class by the scanner.
/// Relative `parent` types are expanded in the method's lexical class context. Late-static parent
/// annotations are expanded in their declaring class context, while late-static child annotations
/// are expanded in the implementation context.
pub fn validate_method_throw_type_covariance(
    codebase: &CodebaseMetadata,
    child_self_class_name: Word,
    child_static_class_name: Word,
    parent_class_name: Word,
    child_method: &FunctionLikeMetadata,
    parent_method: &FunctionLikeMetadata,
) -> Option<SignatureCompatibilityIssue> {
    if !child_method.flags.is_user_defined() {
        return None;
    }

    let (child_throw_type, child_throw_type_id, child_is_implicit) =
        get_method_throw_contract(codebase, child_self_class_name, child_static_class_name, child_method);
    let (parent_throw_type, parent_throw_type_id, _) =
        get_method_throw_contract(codebase, parent_class_name, parent_class_name, parent_method);

    if union_comparator::is_contained_by(
        codebase,
        &child_throw_type,
        &parent_throw_type,
        false,
        false,
        false,
        &mut ComparisonResult::new(),
    ) {
        return None;
    }

    Some(SignatureCompatibilityIssue::IncompatibleThrowType {
        child_type: child_throw_type_id,
        parent_type: parent_throw_type_id,
        child_is_implicit,
    })
}

fn get_method_throw_contract(
    codebase: &CodebaseMetadata,
    self_class_name: Word,
    static_class_name: Word,
    method: &FunctionLikeMetadata,
) -> (TUnion, Word, bool) {
    // Inherited @throws metadata is useful for checking throws in the method body, but it does not
    // narrow the overriding contract unless the method explicitly uses @inheritDoc.
    let inherits_docs = method.flags.inherits_docs();
    let declared_throw_types: Vec<_> =
        method.thrown_types.iter().filter(|thrown_type| !thrown_type.inferred || inherits_docs).collect();

    if declared_throw_types.is_empty() {
        let throwable = TUnion::from_atomic(TAtomic::Object(TObject::new_named(word("Throwable"))));
        return (throwable.clone(), throwable.get_id(), true);
    }

    let mut throw_type = get_never();
    let expansion_options = TypeExpansionOptions {
        self_class: Some(self_class_name),
        static_class_type: StaticClassType::Name(static_class_name),
        function_is_final: method.method_metadata.as_ref().is_some_and(|metadata| metadata.is_final),
        ..Default::default()
    };

    for thrown_type in declared_throw_types {
        let mut thrown_type_union = thrown_type.type_union.clone();
        if thrown_type_union.is_expandable() {
            expand_union(codebase, &mut thrown_type_union, &expansion_options);
        }

        if thrown_type_union.is_void() {
            continue;
        }

        thrown_type_union.types.to_mut().retain(|atomic| !atomic.is_void());
        if thrown_type_union.is_never() {
            continue;
        }

        throw_type = combine_union_types(&throw_type, &thrown_type_union, codebase, CombinerOptions::default());
    }

    let display_type = if throw_type.is_never() { word("void") } else { throw_type.get_id() };

    (throw_type, display_type, false)
}

/// A trait is not a type: `self` in a trait method stands for the class that uses the trait.
fn replace_used_trait_with_class(codebase: &CodebaseMetadata, type_union: &mut TUnion, class_name: Word) {
    let names_used_trait = |atomic: &TAtomic| {
        matches!(atomic, TAtomic::Object(TObject::Named(named_object))
            if codebase.get_class_like(named_object.name.as_bytes()).is_some_and(|metadata| metadata.kind.is_trait())
                && codebase.class_uses_trait(class_name.as_bytes(), named_object.name.as_bytes()))
    };

    if !type_union.types.iter().any(names_used_trait) {
        return;
    }

    for atomic in type_union.types.to_mut() {
        if names_used_trait(atomic)
            && let TAtomic::Object(TObject::Named(named_object)) = atomic
        {
            named_object.name = trait_user(codebase, class_name, named_object.name);
        }
    }
}

/// The class through which `class_name` gets the trait: itself, or the nearest parent that uses it.
fn trait_user(codebase: &CodebaseMetadata, class_name: Word, trait_name: Word) -> Word {
    let trait_name = codebase.get_class_like(trait_name.as_bytes()).map_or(trait_name, |metadata| metadata.name);
    let mut user = class_name;
    while let Some(metadata) = codebase.get_class_like(user.as_bytes())
        && !metadata.direct_trait_names().any(|name| name == trait_name)
        && let Some(parent) = metadata.direct_parent_class
        && codebase.class_uses_trait(parent.as_bytes(), trait_name.as_bytes())
    {
        user = parent;
    }

    codebase.get_class_like(user.as_bytes()).map_or(user, |metadata| metadata.original_name)
}

/// Validates that a child method signature is compatible with a parent method signature.
///
/// This function checks the Liskov Substitution Principle (LSP) rules:
/// - Static modifier must match exactly (invariant)
/// - Visibility can only widen (public >= protected >= private)
/// - Parameters are contravariant (child must accept >= parent accepts)
/// - Return type is covariant (child must return <= parent returns)
/// - Return type declaration must be present when a non-builtin parent declares one
///   (builtin declarations may be tentative, where omission only deprecates)
/// - Parameter count (child must accept at least parent's required parameters)
/// - Parameter names should match (warning only - breaks named arguments)
///
/// # Arguments
///
/// * `codebase` - The codebase metadata for type lookups
/// * `child_class_name` - The fully qualified name of the class containing the overriding method
/// * `child_method` - The overriding method
/// * `parent_method` - The parent/interface method being overridden/implemented
/// * `parent_is_final` - Finality added where the parent imports a trait method
///
/// # Returns
///
/// A vector of issues found. Empty vector if signatures are fully compatible.
/// Errors are returned first, then warnings.
pub fn validate_method_signature_compatibility(
    codebase: &CodebaseMetadata,
    child_class_name: Word,
    parent_class_name: Word,
    child_method: &FunctionLikeMetadata,
    parent_method: &FunctionLikeMetadata,
    parent_is_final: bool,
) -> Vec<SignatureCompatibilityIssue> {
    if !child_method.flags.is_user_defined() {
        // The child method is not user-defined; skip validation.
        return Vec::new();
    }

    let mut issues = Vec::new();

    let Some(child_method_meta) = child_method.method_metadata.as_ref() else {
        return issues;
    };

    let Some(parent_method_meta) = parent_method.method_metadata.as_ref() else {
        return issues;
    };

    if parent_method_meta.is_final || parent_is_final {
        issues.push(SignatureCompatibilityIssue::FinalMethodOverride);

        return issues;
    }

    if child_method_meta.is_static != parent_method_meta.is_static {
        issues.push(SignatureCompatibilityIssue::StaticModifierMismatch {
            child_is_static: child_method_meta.is_static,
            parent_is_static: parent_method_meta.is_static,
        });

        return issues;
    }

    if !parent_method.flags.is_magic_method()
        && is_visibility_narrowed(child_method_meta.visibility, parent_method_meta.visibility)
    {
        issues.push(SignatureCompatibilityIssue::VisibilityNarrowed {
            child_visibility: child_method_meta.visibility,
            parent_visibility: parent_method_meta.visibility,
        });

        return issues;
    }

    let is_optional =
        |parameter: &FunctionLikeParameterMetadata| parameter.flags.has_default() || parameter.flags.is_variadic();
    let required_count = |parameters: &[FunctionLikeParameterMetadata]| {
        parameters.iter().filter(|parameter| !is_optional(parameter)).count()
    };
    let child_variadic = child_method.parameters.last().filter(|parameter| parameter.flags.is_variadic());
    let child_param_for = |index: usize| child_method.parameters.get(index).or(child_variadic);
    let parent_variadic = parent_method.parameters.last().filter(|parameter| parameter.flags.is_variadic());
    let parent_param_for = |index: usize| parent_method.parameters.get(index).or(parent_variadic);
    let compared_count = if parent_variadic.is_some() {
        parent_method.parameters.len().max(child_method.parameters.len())
    } else {
        parent_method.parameters.len()
    };

    let count_mismatch = || SignatureCompatibilityIssue::ParameterCountMismatch {
        child_required_count: required_count(&child_method.parameters),
        parent_required_count: required_count(&parent_method.parameters),
    };

    for (index, parent_param) in parent_method.parameters.iter().enumerate() {
        let Some(child_param) = child_param_for(index) else {
            issues.push(count_mismatch());

            return issues;
        };

        if is_optional(parent_param) && !is_optional(child_param) {
            issues.push(count_mismatch());

            return issues;
        }
    }

    if child_method.parameters.iter().skip(parent_method.parameters.len()).any(|parameter| !is_optional(parameter)) {
        issues.push(count_mismatch());

        return issues;
    }

    if parent_variadic.is_some() && child_variadic.is_none() {
        issues.push(SignatureCompatibilityIssue::VariadicParameterDropped);

        return issues;
    }

    for (index, parent_param) in (0..compared_count).filter_map(|index| Some((index, parent_param_for(index)?))) {
        if let Some(child_param) = child_param_for(index)
            && child_param.flags.is_by_reference() != parent_param.flags.is_by_reference()
        {
            issues.push(SignatureCompatibilityIssue::ParameterByReferenceMismatch {
                parameter_index: index,
                child_is_by_reference: child_param.flags.is_by_reference(),
            });

            return issues;
        }
    }

    if parent_method.flags.is_by_reference() && !child_method.flags.is_by_reference() {
        issues.push(SignatureCompatibilityIssue::ReturnByReferenceMismatch);

        return issues;
    }

    let child_expansion_options = TypeExpansionOptions {
        self_class: Some(child_class_name),
        static_class_type: StaticClassType::Name(child_class_name),
        function_is_final: child_method_meta.is_final,
        ..Default::default()
    };
    let parent_expansion_options =
        TypeExpansionOptions { self_class: Some(parent_class_name), ..child_expansion_options.clone() };

    let mut parent_method_templates = TemplateResult::default();
    let mut renames_parent_method_templates = false;
    for ((parent_name, parent_template), (child_name, child_template)) in
        parent_method.template_types.iter().zip(child_method.template_types.iter())
    {
        if parent_template.defining_entity != child_template.defining_entity {
            renames_parent_method_templates = true;
            parent_method_templates.add_lower_bound(
                *parent_name,
                parent_template.defining_entity,
                TUnion::from_atomic(TAtomic::GenericParameter(TGenericParameter::new(
                    *child_name,
                    Arc::new(child_template.constraint.clone()),
                    child_template.defining_entity,
                ))),
            );
        }
    }

    for (index, parent_param) in (0..compared_count).filter_map(|index| Some((index, parent_param_for(index)?))) {
        let Some(child_param) = child_param_for(index) else {
            continue;
        };

        if parent_param.type_declaration_metadata.is_none()
            && !parent_method.flags.is_built_in()
            && let Some(child_declaration) = &child_param.type_declaration_metadata
            && !child_declaration.type_union.is_mixed()
        {
            issues.push(SignatureCompatibilityIssue::IncompatibleParameterType {
                parameter_index: index,
                child_type: child_declaration.type_union.get_id(),
                parent_type: get_mixed().get_id(),
            });

            return issues;
        }

        let parent_param_type = match (&parent_param.type_metadata, &parent_param.type_declaration_metadata) {
            (Some(docblock), Some(native))
                if docblock.from_docblock
                    && !native.from_docblock
                    && !docblock.type_union.has_template_types()
                    && !docblock.type_union.is_expandable()
                    && !native.type_union.has_template_types()
                    && !union_comparator::is_contained_by(
                        codebase,
                        &docblock.type_union,
                        &native.type_union,
                        false,
                        false,
                        false,
                        &mut ComparisonResult::new(),
                    ) =>
            {
                &native.type_union
            }
            (Some(t), _) => &t.type_union,
            (None, _) => continue,
        };

        let child_param_type = match &child_param.type_metadata {
            Some(t) => &t.type_union,
            None => continue,
        };

        let mut expanded_parent_param_type = if renames_parent_method_templates {
            inferred_type_replacer::replace(parent_param_type, &parent_method_templates, codebase)
        } else {
            parent_param_type.clone()
        };
        let mut expanded_child_param_type = child_param_type.clone();

        if expanded_parent_param_type.is_expandable() {
            expand_union(codebase, &mut expanded_parent_param_type, &parent_expansion_options);
        }
        replace_used_trait_with_class(codebase, &mut expanded_child_param_type, child_class_name);
        if expanded_child_param_type.is_expandable() {
            expand_union(codebase, &mut expanded_child_param_type, &child_expansion_options);
        }

        let is_compatible = union_comparator::is_contained_by(
            codebase,
            &expanded_parent_param_type,
            &expanded_child_param_type,
            false,
            false,
            false,
            &mut ComparisonResult::new(),
        ) && !native_int_only_fits_as_float(
            parent_param.type_declaration_metadata.as_ref().map(|metadata| &metadata.type_union),
            child_param.type_declaration_metadata.as_ref().map(|metadata| &metadata.type_union),
        );

        if !is_compatible {
            issues.push(SignatureCompatibilityIssue::IncompatibleParameterType {
                parameter_index: index,
                child_type: expanded_child_param_type.get_id(),
                parent_type: expanded_parent_param_type.get_id(),
            });

            return issues;
        }

        if let (Some(parent_native), Some(child_native)) =
            (&parent_param.type_declaration_metadata, &child_param.type_declaration_metadata)
            && !parent_native.from_docblock
            && !child_native.from_docblock
        {
            let mut parent_native_type = parent_native.type_union.clone();
            let mut child_native_type = child_native.type_union.clone();
            expand_union(codebase, &mut parent_native_type, &parent_expansion_options);
            replace_used_trait_with_class(codebase, &mut child_native_type, child_class_name);
            expand_union(codebase, &mut child_native_type, &child_expansion_options);

            if !union_comparator::is_contained_by(
                codebase,
                &parent_native_type,
                &child_native_type,
                false,
                false,
                false,
                &mut ComparisonResult::new(),
            ) || native_int_only_fits_as_float(Some(&parent_native.type_union), Some(&child_native.type_union))
            {
                issues.push(SignatureCompatibilityIssue::IncompatibleParameterType {
                    parameter_index: index,
                    child_type: child_native_type.get_id(),
                    parent_type: parent_native_type.get_id(),
                });

                return issues;
            }
        }
    }

    for (index, parent_param) in parent_method.parameters.iter().enumerate() {
        let Some(child_param) = child_method.parameters.get(index) else {
            continue;
        };

        if parent_param.name != child_param.name && !parent_method.flags.forbids_named_arguments() {
            issues.push(SignatureCompatibilityIssue::ParameterNameMismatch {
                parameter_index: index,
                child_name: child_param.name.0,
                parent_name: parent_param.name.0,
            });
        }
    }

    if let Some(parent_return) = &parent_method.return_type_declaration_metadata
        && child_method.return_type_declaration_metadata.is_none()
        && !parent_method.flags.is_built_in()
    {
        let mut expanded_parent_return_type = parent_return.type_union.clone();
        if expanded_parent_return_type.is_expandable() {
            expand_union(codebase, &mut expanded_parent_return_type, &parent_expansion_options);
        }

        issues.push(SignatureCompatibilityIssue::MissingReturnTypeDeclaration {
            parent_type: expanded_parent_return_type.get_id(),
        });
        return issues;
    }

    if let (Some(parent_return), Some(child_return)) =
        (&parent_method.return_type_declaration_metadata, &child_method.return_type_declaration_metadata)
    {
        let mut expanded_parent_return_type = parent_return.type_union.clone();
        let mut expanded_child_return_type = child_return.type_union.clone();

        if expanded_parent_return_type.is_expandable() {
            expand_union(codebase, &mut expanded_parent_return_type, &parent_expansion_options);
        }
        replace_used_trait_with_class(codebase, &mut expanded_child_return_type, child_class_name);
        if expanded_child_return_type.is_expandable() {
            expand_union(codebase, &mut expanded_child_return_type, &child_expansion_options);
        }

        let mut comparison_result = ComparisonResult::new();
        let is_compatible = (!child_return.type_union.is_void() || parent_return.type_union.is_void())
            && union_comparator::is_contained_by(
                codebase,
                &expanded_child_return_type,
                &expanded_parent_return_type,
                false,
                false,
                false,
                &mut comparison_result,
            )
            && !native_int_only_fits_as_float(Some(&child_return.type_union), Some(&parent_return.type_union));

        if !is_compatible {
            issues.push(SignatureCompatibilityIssue::IncompatibleReturnType {
                child_type: expanded_child_return_type.get_id(),
                parent_type: expanded_parent_return_type.get_id(),
            });
            return issues;
        }
    }

    if let (Some(parent_return), Some(child_return)) =
        (&parent_method.return_type_metadata, &child_method.return_type_metadata)
        && (child_return.from_docblock || (parent_return.from_docblock && !parent_method.flags.is_magic_method()))
    {
        let mut expanded_parent_return_type = parent_return.type_union.clone();
        let mut expanded_child_return_type = child_return.type_union.clone();

        let expansion_options = TypeExpansionOptions {
            self_class: Some(child_class_name),
            static_class_type: StaticClassType::Name(child_class_name),
            ..Default::default()
        };

        if expanded_parent_return_type.is_expandable() {
            expand_union(
                codebase,
                &mut expanded_parent_return_type,
                &TypeExpansionOptions { self_class: Some(parent_class_name), ..expansion_options.clone() },
            );
        }
        replace_used_trait_with_class(codebase, &mut expanded_child_return_type, child_class_name);
        if expanded_child_return_type.is_expandable() {
            expand_union(codebase, &mut expanded_child_return_type, &expansion_options);
        }

        if !expanded_parent_return_type.has_template_types() && !expanded_child_return_type.has_template_types() {
            let mut comparison_result = ComparisonResult::new();
            let is_compatible = union_comparator::is_return_type_contained_by(
                codebase,
                &expanded_child_return_type,
                &expanded_parent_return_type,
                false,
                &mut comparison_result,
            );

            if !is_compatible
                && (child_return.from_docblock
                    || !union_comparator::can_expression_types_be_identical(
                        codebase,
                        &expanded_child_return_type,
                        &expanded_parent_return_type,
                        false,
                        false,
                    ))
            {
                issues.push(SignatureCompatibilityIssue::IncompatibleReturnType {
                    child_type: expanded_child_return_type.get_id(),
                    parent_type: expanded_parent_return_type.get_id(),
                });
                return issues;
            }
        }
    }

    issues
}

/// PHP's signature check does not let `int` stand in for `float`, unlike argument passing: a native `int` must meet
/// a native type that accepts ints itself.
fn native_int_only_fits_as_float(narrower: Option<&TUnion>, wider: Option<&TUnion>) -> bool {
    let (Some(narrower), Some(wider)) = (narrower, wider) else {
        return false;
    };

    narrower.types.iter().any(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::Integer(_))))
        && wider.types.iter().any(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::Float(_))))
        && !wider.types.iter().any(|atomic| {
            matches!(
                atomic,
                TAtomic::Mixed(_)
                    | TAtomic::Scalar(TScalar::Integer(_) | TScalar::Generic | TScalar::Numeric | TScalar::ArrayKey)
            )
        })
}

const fn is_visibility_narrowed(child_visibility: Visibility, parent_visibility: Visibility) -> bool {
    matches!(
        (parent_visibility, child_visibility),
        (Visibility::Public, Visibility::Protected | Visibility::Private)
            | (Visibility::Protected, Visibility::Private)
    )
}
