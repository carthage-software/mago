use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::Arc;

use std::collections::HashSet;

use foldhash::fast::FixedState;

use mago_word::Word;
use mago_word::empty_word;

use crate::identifier::function_like::FunctionLikeIdentifier;
use crate::identifier::method::MethodIdentifier;
use crate::metadata::CodebaseMetadata;
use crate::metadata::class_like::ClassLikeMetadata;
use crate::metadata::function_like::FunctionLikeMetadata;
use crate::ttype::GenericParent;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::alias::TAlias;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::key::ArrayKey;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::callable::TCallableSignature;
use crate::ttype::atomic::callable::parameter::TCallableParameter;
use crate::ttype::atomic::conditional::TConditional;
use crate::ttype::atomic::derived::TDerived;
use crate::ttype::atomic::derived::index_access::TIndexAccess;
use crate::ttype::atomic::derived::int_mask::TIntMask;
use crate::ttype::atomic::derived::int_mask_of::TIntMaskOf;
use crate::ttype::atomic::derived::intersection::TDerivedIntersection;
use crate::ttype::atomic::derived::key_of::TKeyOf;
use crate::ttype::atomic::derived::new::TNew;
use crate::ttype::atomic::derived::properties_of::TPropertiesOf;
use crate::ttype::atomic::derived::template_type::TTemplateType;
use crate::ttype::atomic::derived::value_of::TValueOf;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::mixed::TMixed;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::r#enum::TEnum;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::atomic::reference::TGlobalReferenceSelector;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::atomic::reference::TReferenceMemberSelector;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::atomic::scalar::int::TInteger;
use crate::ttype::atomic::scalar::string::TString;
use crate::ttype::atomic::scalar::string::TStringLiteral;
use crate::ttype::builder::open_shape_from_intersection;
use crate::ttype::combiner;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator;
use crate::ttype::comparator::union_comparator::can_expression_types_be_identical;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

thread_local! {
    /// Thread-local set for tracking currently expanding aliases (cycle detection).
    /// Uses a HashSet for accurate tracking without false positives from hash collisions.
    pub(crate) static EXPANDING_ALIASES: RefCell<HashSet<(Word, Word), FixedState>> = const { RefCell::new(HashSet::with_hasher(FixedState::with_seed(0))) };

    /// Thread-local set for tracking objects whose type parameters are being expanded (cycle detection).
    static EXPANDING_OBJECT_PARAMS: RefCell<HashSet<Word, FixedState>> = const { RefCell::new(HashSet::with_hasher(FixedState::with_seed(0))) };

    /// Thread-local set for tracking class constants whose inferred initializer is currently
    /// being expanded. Used to break cycles like `const int b = self::b;` where the inferred
    /// type of a constant is a reference to itself.
    static EXPANDING_CONSTANTS: RefCell<HashSet<(Word, Word), FixedState>> = const { RefCell::new(HashSet::with_hasher(FixedState::with_seed(0))) };

    /// Thread-local set for tracking `properties-of` types being expanded, so a property typed with the
    /// `properties-of` of its own class does not expand forever.
    static EXPANDING_PROPERTIES_OF: RefCell<HashSet<Word, FixedState>> = const { RefCell::new(HashSet::with_hasher(FixedState::with_seed(0))) };
}

/// RAII guard for `properties-of` expansion cycle detection.
struct PropertiesOfExpansionGuard {
    id: Word,
}

impl PropertiesOfExpansionGuard {
    #[must_use]
    fn try_new(id: Word) -> Option<Self> {
        EXPANDING_PROPERTIES_OF.with(|set| set.borrow_mut().insert(id)).then_some(Self { id })
    }
}

impl Drop for PropertiesOfExpansionGuard {
    fn drop(&mut self) {
        EXPANDING_PROPERTIES_OF.with(|set| set.borrow_mut().remove(&self.id));
    }
}

/// RAII guard to ensure alias expansion state is properly cleaned up.
/// This guarantees the alias is removed from the set even if the expansion panics.
pub(crate) struct AliasExpansionGuard {
    class_name: Word,
    alias_name: Word,
}

impl AliasExpansionGuard {
    #[must_use]
    pub(crate) fn new(class_name: Word, alias_name: Word) -> Self {
        EXPANDING_ALIASES.with(|set| set.borrow_mut().insert((class_name, alias_name)));
        Self { class_name, alias_name }
    }
}

impl Drop for AliasExpansionGuard {
    fn drop(&mut self) {
        EXPANDING_ALIASES.with(|set| set.borrow_mut().remove(&(self.class_name, self.alias_name)));
    }
}

/// RAII guard for object type parameter expansion cycle detection.
struct ObjectParamsExpansionGuard {
    object_name: Word,
}

impl ObjectParamsExpansionGuard {
    #[must_use]
    fn try_new(object_name: Word) -> Option<Self> {
        EXPANDING_OBJECT_PARAMS.with(|set| {
            let mut set = set.borrow_mut();
            if set.contains(&object_name) {
                None
            } else {
                set.insert(object_name);
                Some(Self { object_name })
            }
        })
    }
}

impl Drop for ObjectParamsExpansionGuard {
    fn drop(&mut self) {
        EXPANDING_OBJECT_PARAMS.with(|set| set.borrow_mut().remove(&self.object_name));
    }
}

/// RAII guard for class constant inferred-initializer expansion cycle detection.
///
/// A constant whose initializer references itself (directly via `self::FOO` or
/// transitively via another constant) would otherwise drive `expand_member_reference`
/// into infinite recursion. The guard tracks `(class_name, constant_name)` pairs that
/// are currently being expanded and refuses re-entry.
struct ConstantExpansionGuard {
    class_name: Word,
    constant_name: Word,
}

impl ConstantExpansionGuard {
    #[must_use]
    fn try_new(class_name: Word, constant_name: Word) -> Option<Self> {
        EXPANDING_CONSTANTS.with(|set| {
            let mut set = set.borrow_mut();
            if set.contains(&(class_name, constant_name)) {
                None
            } else {
                set.insert((class_name, constant_name));
                Some(Self { class_name, constant_name })
            }
        })
    }
}

impl Drop for ConstantExpansionGuard {
    fn drop(&mut self) {
        EXPANDING_CONSTANTS.with(|set| set.borrow_mut().remove(&(self.class_name, self.constant_name)));
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum StaticClassType {
    #[default]
    None,
    /// The late-static type is bound to this exact class at the call site.
    Exact(Word),
    /// The class is known, but late-static identity must be preserved.
    Name(Word),
    /// The late-static type is bound to a potentially specialized object.
    Object(TObject),
    Generic(TGenericParameter),
}

#[derive(Debug, Clone, Default)]
pub struct TypeExpansionOptions {
    pub self_class: Option<Word>,
    pub static_class_type: StaticClassType,
    pub function_is_final: bool,
    /// True when expanding the return type of a method resolved through `@mixin`:
    /// a pre-bound `static` that reaches the receiver through mixin tags rebinds
    /// to the receiver. Elsewhere the mixin relationship between two class names
    /// says nothing about how a value was obtained, so no rebinding happens.
    pub allow_mixin_static_rebind: bool,
    /// Keep operators that depend on call arguments while binding their class-relative types.
    pub preserve_parameter_dependencies: bool,
    /// Keep conditional types whose subject is a template, so they can be evaluated once it is bound.
    pub preserve_template_conditionals: bool,
}

/// Expands a type union, resolving special types like `self`, `static`, `parent`,
/// type aliases, class constants, and generic type parameters.
pub fn expand_union(codebase: &CodebaseMetadata, return_type: &mut TUnion, options: &TypeExpansionOptions) {
    if !return_type.is_expandable() {
        return;
    }

    expand_union_inner(codebase, return_type, options);
}

fn expand_shared_union(codebase: &CodebaseMetadata, return_type: &mut Arc<TUnion>, options: &TypeExpansionOptions) {
    if return_type.is_expandable() {
        expand_union_inner(codebase, Arc::make_mut(return_type), options);
    }
}

fn expand_union_inner(codebase: &CodebaseMetadata, return_type: &mut TUnion, options: &TypeExpansionOptions) {
    let mut types = std::mem::take(&mut return_type.types).into_owned();
    let mut new_return_type_parts: Vec<TAtomic> = Vec::new();
    let mut has_skipped = false;

    types.retain_mut(|return_type_part| {
        let mut skip_key = false;
        expand_atomic(return_type_part, codebase, options, &mut skip_key, &mut new_return_type_parts);

        if skip_key {
            has_skipped = true;
            false
        } else {
            true
        }
    });

    if has_skipped {
        new_return_type_parts.append(&mut types);

        if new_return_type_parts.is_empty() {
            new_return_type_parts.push(TAtomic::Mixed(TMixed::new()));
        }

        types = if new_return_type_parts.len() > 1 {
            combiner::combine(new_return_type_parts, codebase, combiner::CombinerOptions::default())
        } else {
            new_return_type_parts
        };
    } else if types.len() > 1 {
        types = combiner::combine(types, codebase, combiner::CombinerOptions::default());
    }

    return_type.types = Cow::Owned(types);
}

pub(crate) fn expand_atomic(
    return_type_part: &mut TAtomic,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
    skip_key: &mut bool,
    new_return_type_parts: &mut Vec<TAtomic>,
) {
    match return_type_part {
        TAtomic::Array(array_type) => match array_type {
            TArray::Keyed(keyed_data) => {
                if let Some((key_parameter, value_parameter)) = &mut keyed_data.parameters {
                    expand_shared_union(codebase, key_parameter, options);
                    expand_shared_union(codebase, value_parameter, options);
                }

                if let Some(known_items) = keyed_data.known_items.as_mut().map(Arc::make_mut) {
                    // Check if any keys need resolution
                    let needs_key_resolution = known_items.keys().any(|k| k.is_class_like_constant());

                    if needs_key_resolution {
                        let old_items = std::mem::take(known_items);
                        for (key, (is_optional, mut value_type)) in old_items {
                            expand_union(codebase, &mut value_type, options);
                            let resolved_key = resolve_array_key(key, codebase, options);
                            known_items.insert(resolved_key, (is_optional, value_type));
                        }
                    } else {
                        for (_, item_type) in known_items.values_mut() {
                            expand_union(codebase, item_type, options);
                        }
                    }
                }
            }
            TArray::List(list_data) => {
                expand_shared_union(codebase, &mut list_data.element_type, options);

                if let Some(known_elements) = list_data.known_elements.as_mut().map(Arc::make_mut) {
                    for (_, element_type) in known_elements.values_mut() {
                        expand_union(codebase, element_type, options);
                    }
                }
            }
        },
        TAtomic::Object(object) => {
            if let Some(parameter) = resolve_generic_static_type(object, codebase, options) {
                *skip_key = true;
                new_return_type_parts.push(TAtomic::GenericParameter(parameter));
            } else {
                expand_object(object, codebase, options);
            }
        }
        TAtomic::Callable(TCallable::Signature(signature)) => {
            if let Some(return_type) = &mut signature.return_type {
                expand_shared_union(codebase, return_type, options);
            }

            for param in signature.get_parameters_mut() {
                if param.get_type_signature().is_some_and(TType::is_expandable)
                    && let Some(param_type) = param.get_type_signature_mut()
                {
                    expand_union_inner(codebase, param_type, options);
                }

                if let Some(out_type) = param.get_out_type_mut() {
                    expand_union(codebase, out_type, options);
                }

                if let Some(closure_this_type) = param.get_closure_this_type_mut() {
                    expand_union(codebase, closure_this_type, options);
                }
            }

            for constraint in Arc::make_mut(&mut signature.constraints).iter_mut() {
                expand_shared_union(codebase, &mut constraint.input_type, options);
                if options.preserve_parameter_dependencies
                    || !contains_parameter_variable(constraint.parameter_type.as_ref())
                {
                    expand_shared_union(codebase, &mut constraint.parameter_type, options);
                }
            }
        }
        TAtomic::GenericParameter(parameter) => {
            expand_shared_union(codebase, &mut parameter.constraint, options);
        }
        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) => {
            let mut atomic_return_type_parts = vec![];
            expand_atomic(Arc::make_mut(constraint), codebase, options, &mut false, &mut atomic_return_type_parts);

            if !atomic_return_type_parts.is_empty() {
                *Arc::make_mut(constraint) = atomic_return_type_parts.remove(0);
            }
        }
        TAtomic::Reference(TReference::Member { class_like_name, member_selector }) => {
            *skip_key = true;
            expand_member_reference(*class_like_name, member_selector, codebase, options, new_return_type_parts);
        }
        TAtomic::Reference(TReference::Global { selector }) => {
            *skip_key = true;
            expand_global_reference(selector, codebase, options, new_return_type_parts);
        }
        TAtomic::Reference(TReference::Symbol { name, parameters: None, intersection_types: None, .. }) => {
            if codebase.get_class_like_by_name(*name).is_none()
                && let Some(constant_name) = codebase.get_constant_name_of_type_reference(name.as_bytes())
            {
                *skip_key = true;
                expand_global_reference(
                    &TGlobalReferenceSelector::Identifier(constant_name),
                    codebase,
                    options,
                    new_return_type_parts,
                );
            }
        }
        TAtomic::Callable(TCallable::Alias(id)) => {
            if let Some(value) = get_atomic_of_function_like_identifier(id, codebase) {
                *skip_key = true;
                new_return_type_parts.push(value);
            }
        }
        TAtomic::Conditional(conditional) => {
            if (options.preserve_parameter_dependencies && contains_parameter_variable(conditional))
                || (options.preserve_template_conditionals && conditional.subject.has_template_types())
            {
                expand_shared_union(codebase, &mut conditional.subject, options);
                expand_shared_union(codebase, &mut conditional.target, options);
                expand_shared_union(codebase, &mut conditional.then, options);
                expand_shared_union(codebase, &mut conditional.otherwise, options);
                return;
            }

            *skip_key = true;

            let (holds, fails) = evaluate_conditional(conditional, codebase, options);

            if holds {
                let mut then = (*conditional.then).clone();
                expand_union(codebase, &mut then, options);
                new_return_type_parts.extend(then.types.into_owned());
            }

            if fails {
                let mut otherwise = (*conditional.otherwise).clone();
                expand_union(codebase, &mut otherwise, options);
                new_return_type_parts.extend(otherwise.types.into_owned());
            }
        }
        TAtomic::Alias(alias) => {
            *skip_key = true;
            new_return_type_parts.extend(expand_alias(alias, codebase, options));
        }
        TAtomic::Derived(derived) => {
            if options.preserve_parameter_dependencies && contains_parameter_variable(derived) {
                expand_deferred_derived(derived, codebase, options);
                return;
            }

            *skip_key = true;
            new_return_type_parts.extend(match derived {
                TDerived::KeyOf(key_of) => expand_key_of(key_of, codebase, options),
                TDerived::ValueOf(value_of) => expand_value_of(value_of, codebase, options),
                TDerived::IndexAccess(index_access) => expand_index_access(index_access, codebase, options),
                TDerived::IntMask(int_mask) => expand_int_mask(int_mask, codebase, options),
                TDerived::IntMaskOf(int_mask_of) => expand_int_mask_of(int_mask_of, codebase, options),
                TDerived::PropertiesOf(properties_of) => expand_properties_of(properties_of, codebase, options),
                TDerived::New(new_type) => expand_new(new_type, codebase, options),
                TDerived::TemplateType(template_type) => expand_template_type(template_type, codebase, options),
                TDerived::Intersection(intersection) => expand_derived_intersection(intersection, codebase, options),
            });
        }
        TAtomic::Iterable(iterable) => {
            expand_shared_union(codebase, &mut iterable.key_type, options);
            expand_shared_union(codebase, &mut iterable.value_type, options);
        }
        _ => {}
    }
}

fn evaluate_conditional(
    conditional: &TConditional,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> (bool, bool) {
    let is_unresolved = |union: &TUnion| union.has_template_types() || contains_parameter_variable(union);
    if conditional.subject.is_never() || is_unresolved(&conditional.subject) {
        return (true, true);
    }

    let mut subject = (*conditional.subject).clone();
    let mut target = (*conditional.target).clone();
    expand_union(codebase, &mut subject, options);
    expand_union(codebase, &mut target, options);

    if subject.is_never() || is_unresolved(&subject) || is_unresolved(&target) {
        return (true, true);
    }

    if union_comparator::is_contained_by(codebase, &subject, &target, false, false, true, &mut ComparisonResult::new())
    {
        (!conditional.negated, conditional.negated)
    } else if union_comparator::can_be_identical(codebase, &subject, &target) {
        (true, true)
    } else {
        (conditional.negated, !conditional.negated)
    }
}

fn expand_deferred_derived(derived: &mut TDerived, codebase: &CodebaseMetadata, options: &TypeExpansionOptions) {
    if let Some(target) = derived.get_target_type_mut() {
        expand_union(codebase, target, options);
    }

    match derived {
        TDerived::IndexAccess(access) => expand_union(codebase, access.get_index_type_mut(), options),
        TDerived::IntMask(mask) => {
            for value in mask.get_values_mut() {
                expand_union(codebase, value, options);
            }
        }
        TDerived::TemplateType(template) => {
            expand_union(codebase, template.get_object_mut(), options);
            expand_union(codebase, template.get_class_name_mut(), options);
            expand_union(codebase, template.get_template_name_mut(), options);
        }
        TDerived::Intersection(intersection) => {
            if let Some(types) = intersection.get_intersection_types_mut() {
                for ty in types {
                    let mut expanded = TUnion::from_atomic(ty.clone());
                    expand_union(codebase, &mut expanded, options);
                    if expanded.types.len() == 1 {
                        *ty = expanded.types.into_owned().remove(0);
                    }
                }
            }
        }
        _ => {}
    }
}

fn expand_derived_intersection(
    intersection: &TDerivedIntersection,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> Vec<TAtomic> {
    let mut base_type = intersection.get_base_type().clone();
    expand_union(codebase, &mut base_type, options);
    let mut results = base_type.types.into_owned();

    for intersection_type in intersection.get_intersection_types().unwrap_or_default() {
        let mut expanded_intersection = TUnion::from_atomic(intersection_type.clone());
        expand_union(codebase, &mut expanded_intersection, options);

        let mut next_results = Vec::with_capacity(results.len() * expanded_intersection.types.len());
        for base in &results {
            for additional in expanded_intersection.types.as_ref() {
                let base_traversable = crate::ttype::iterable_beside_object_as_traversable(base, additional);
                let base = base_traversable.as_ref().unwrap_or(base);
                let additional_traversable = crate::ttype::iterable_beside_object_as_traversable(additional, base);
                let additional = additional_traversable.as_ref().unwrap_or(additional);
                if let Some(string) = base.intersect_strings(additional) {
                    next_results.push(string);
                    continue;
                }

                if let Some(open_shape) = open_shape_from_intersection(base, additional) {
                    next_results.push(open_shape);
                    continue;
                }

                if let (TAtomic::Array(base_array), TAtomic::Array(additional_array)) = (base, additional)
                    && (base_array.is_sealed_shape_like(additional_array)
                        || (!base_array.has_known_shape() && !additional_array.has_known_shape()))
                {
                    match crate::ttype::intersect_union_types(
                        &TUnion::from_atomic(base.clone()),
                        &TUnion::from_atomic(additional.clone()),
                        codebase,
                    ) {
                        Some(intersection) => next_results.extend(intersection.types.into_owned()),
                        None => next_results.push(TAtomic::Never),
                    }
                    continue;
                }

                let mut result = base.clone();
                if !result.add_intersection_type(additional.clone()) {
                    result = additional.clone();
                    if !result.add_intersection_type(base.clone()) {
                        let Some(narrowed) = crate::ttype::intersect_union_types(
                            &TUnion::from_atomic(base.clone()),
                            &TUnion::from_atomic(additional.clone()),
                            codebase,
                        ) else {
                            if !can_expression_types_be_identical(
                                codebase,
                                &TUnion::from_atomic(base.clone()),
                                &TUnion::from_atomic(additional.clone()),
                                false,
                                false,
                            ) {
                                continue;
                            }

                            return vec![TAtomic::Derived(TDerived::Intersection(intersection.clone()))];
                        };
                        next_results.extend(narrowed.types.into_owned());
                        continue;
                    }
                }

                next_results.push(result);
            }
        }
        results = next_results;
    }

    if results.is_empty() { vec![TAtomic::Never] } else { results }
}

/// Resolves a `ClassLikeConstant` array key to its concrete `Integer` or `String` value.
///
/// Looks up the class constant or enum case in the codebase metadata and returns:
/// - `ArrayKey::Integer(value)` if the constant resolves to a literal integer
/// - `ArrayKey::String(value)` if the constant resolves to a literal string
/// - The original key unchanged if it cannot be resolved
fn resolve_array_key(key: ArrayKey, codebase: &CodebaseMetadata, options: &TypeExpansionOptions) -> ArrayKey {
    let ArrayKey::ClassLikeConstant { class_like_name, constant_name } = key else {
        return key;
    };

    if constant_name.as_bytes().eq_ignore_ascii_case(b"class") {
        let mut class_strings = Vec::new();
        expand_member_reference(
            class_like_name,
            &TReferenceMemberSelector::Identifier(constant_name),
            codebase,
            options,
            &mut class_strings,
        );

        return match class_strings.as_slice() {
            [TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Literal { value }))] => {
                ArrayKey::String(*value)
            }
            _ => key,
        };
    }

    // Resolve self/static/this/parent to the actual class name
    let resolved_class_name = {
        let name_lc = class_like_name.to_ascii_lowercase();
        match name_lc.as_bytes() {
            b"self" => options.self_class.unwrap_or(class_like_name),
            b"static" | b"$this" => {
                if let StaticClassType::Exact(name) | StaticClassType::Name(name) = &options.static_class_type {
                    *name
                } else {
                    options.self_class.unwrap_or(class_like_name)
                }
            }
            b"parent" => {
                if let Some(self_class) = options.self_class
                    && let Some(class_metadata) = codebase.get_class_like_by_name(self_class)
                    && let Some(parent) = class_metadata.direct_parent_class
                {
                    parent
                } else {
                    class_like_name
                }
            }
            _ => class_like_name,
        }
    };

    let Some(class_like) = codebase.get_class_like_by_name(resolved_class_name) else {
        return ArrayKey::ClassLikeConstant { class_like_name, constant_name };
    };

    // Try class constants first
    if let Some(constant) = class_like.constants.get(&constant_name)
        && let Some(inferred) = constant.inferred_type.as_ref().filter(|inferred| inferred.is_single())
    {
        match inferred.get_single() {
            TAtomic::Scalar(TScalar::Integer(TInteger::Literal(i))) => {
                return ArrayKey::Integer(*i);
            }
            TAtomic::Scalar(TScalar::String(TString { literal: Some(TStringLiteral::Value(s)), .. })) => {
                return ArrayKey::from_string(*s);
            }
            _ => {}
        }
    }

    // Try enum cases
    if let Some(enum_case) = class_like.enum_cases.get(&constant_name)
        && let Some(value_type) = &enum_case.value_type
    {
        match value_type {
            TAtomic::Scalar(TScalar::Integer(TInteger::Literal(i))) => {
                return ArrayKey::Integer(*i);
            }
            TAtomic::Scalar(TScalar::String(TString { literal: Some(TStringLiteral::Value(s)), .. })) => {
                return ArrayKey::from_string(*s);
            }
            _ => {}
        }
    }

    // Cannot resolve - keep as-is
    ArrayKey::ClassLikeConstant { class_like_name, constant_name }
}

const MAX_LATE_BOUND_DESCENDANTS: usize = 64;

#[cold]
fn expand_member_reference(
    class_like_name: Word,
    member_selector: &TReferenceMemberSelector,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
    new_return_type_parts: &mut Vec<TAtomic>,
) {
    if class_like_name.as_bytes().eq_ignore_ascii_case(b"static") {
        let (static_class, is_exact) = match &options.static_class_type {
            StaticClassType::Exact(name) => (Some(*name), true),
            StaticClassType::Name(name) => (Some(*name), false),
            StaticClassType::Object(TObject::Named(named)) => (Some(named.name), false),
            StaticClassType::Object(TObject::Enum(enumeration)) => (Some(enumeration.name), true),
            _ => (options.self_class, false),
        };

        let Some(static_class) = static_class.and_then(|name| codebase.get_class_like_by_name(name)) else {
            new_return_type_parts.push(TAtomic::Mixed(TMixed::new()));
            return;
        };

        if !is_exact
            && !static_class.flags.is_final()
            && matches!(member_selector, TReferenceMemberSelector::Identifier(name) if name.as_bytes().eq_ignore_ascii_case(b"class"))
        {
            let mut class_string = TAtomic::Scalar(TScalar::class_string_of_type(TAtomic::Object(TObject::Named(
                TNamedObject::new_static(static_class.original_name),
            ))));
            expand_atomic(&mut class_string, codebase, options, &mut false, new_return_type_parts);
            new_return_type_parts.push(class_string);
            return;
        }

        expand_member_reference(static_class.name, member_selector, codebase, options, new_return_type_parts);
        if !is_exact
            && !static_class.flags.is_final()
            && let Some(descendants) = codebase.all_class_like_descendants.get(&static_class.name)
            && descendants.len() <= MAX_LATE_BOUND_DESCENDANTS
        {
            for descendant in descendants {
                expand_member_reference(*descendant, member_selector, codebase, options, new_return_type_parts);
            }
        }

        return;
    }

    let class_like_name = if class_like_name.as_bytes().eq_ignore_ascii_case(b"parent") {
        options
            .self_class
            .and_then(|name| codebase.get_class_like_by_name(name))
            .and_then(|metadata| metadata.direct_parent_class)
            .unwrap_or(class_like_name)
    } else {
        class_like_name
    };

    if let TReferenceMemberSelector::Identifier(member_name) = member_selector
        && member_name.as_bytes().eq_ignore_ascii_case(b"class")
    {
        let class_like = codebase.get_class_like_by_name(class_like_name);
        let trait_user = options
            .self_class
            .filter(|self_class| codebase.class_uses_trait(self_class.as_bytes(), class_like_name.as_bytes()))
            .and_then(|self_class| codebase.get_class_like_by_name(self_class));

        let class_string = match class_like {
            Some(class_like) if class_like.kind.is_trait() => match trait_user {
                Some(trait_user) => TScalar::literal_class_string(trait_user.original_name),
                None => TScalar::class_string_of_type(TAtomic::Object(TObject::Named(TNamedObject::new(
                    class_like.original_name,
                )))),
            },
            Some(class_like)
                if class_like.original_name.as_bytes().eq_ignore_ascii_case(class_like_name.as_bytes()) =>
            {
                TScalar::literal_class_string(class_like.original_name)
            }
            None if class_like_name.as_bytes().eq_ignore_ascii_case(b"parent") => TScalar::class_string(),
            _ => TScalar::literal_class_string(class_like_name),
        };

        new_return_type_parts.push(TAtomic::Scalar(class_string));
        return;
    }

    let Some(class_like) = codebase.get_class_like_by_name(class_like_name) else {
        new_return_type_parts.push(TAtomic::Mixed(TMixed::new()));
        return;
    };

    let (constant, constants) = match member_selector {
        TReferenceMemberSelector::Identifier(name) => (class_like.constants.get_key_value(name), None),
        _ => (None, Some(&class_like.constants)),
    };

    for (constant_name, constant) in
        constant.into_iter().chain(constants.into_iter().flat_map(|constants| constants.iter()))
    {
        if !member_selector.matches(*constant_name) || class_like.enum_cases.contains_key(constant_name) {
            continue;
        }

        if let Some(inferred_type) = constant.inferred_type.as_ref() {
            let Some(_guard) = ConstantExpansionGuard::try_new(class_like_name, *constant_name) else {
                new_return_type_parts.push(TAtomic::Never);
                continue;
            };

            let start = new_return_type_parts.len();
            for inferred_atomic in inferred_type.types.iter() {
                let mut inferred_atomic = inferred_atomic.clone();
                let mut skip_inferred_type = false;
                expand_atomic(&mut inferred_atomic, codebase, options, &mut skip_inferred_type, new_return_type_parts);

                if !skip_inferred_type {
                    new_return_type_parts.push(inferred_atomic);
                }
            }

            if constant.type_declaration.is_some() && new_return_type_parts.len() > start {
                let value = TUnion::from_vec(new_return_type_parts.split_off(start));
                new_return_type_parts
                    .extend(constant.narrow_to_native_type(value, class_like.name, codebase).types.into_owned());
            }
        } else if let Some(type_metadata) = constant.type_metadata.as_ref() {
            let mut constant_type = type_metadata.type_union.clone();
            expand_union(codebase, &mut constant_type, options);
            new_return_type_parts.extend(constant_type.types.into_owned());
        } else {
            new_return_type_parts.push(TAtomic::Mixed(TMixed::new()));
        }
    }

    if let TReferenceMemberSelector::Identifier(name) = member_selector {
        if class_like.enum_cases.contains_key(name) {
            new_return_type_parts.push(TAtomic::Object(TObject::new_enum_case(class_like.original_name, *name)));
        }
    } else if matches!(member_selector, TReferenceMemberSelector::Wildcard) && !class_like.enum_cases.is_empty() {
        new_return_type_parts.push(TAtomic::Object(TObject::new_enum(class_like.original_name)));
    } else {
        for enum_case_name in class_like.enum_cases.keys() {
            if !member_selector.matches(*enum_case_name) {
                continue;
            }
            new_return_type_parts
                .push(TAtomic::Object(TObject::new_enum_case(class_like.original_name, *enum_case_name)));
        }
    }

    if let TReferenceMemberSelector::Identifier(member_name) = member_selector
        && class_like.type_aliases.contains_key(member_name)
    {
        new_return_type_parts.extend(expand_alias(
            &TAlias::new(class_like.original_name, *member_name),
            codebase,
            options,
        ));
    }

    if new_return_type_parts.is_empty() {
        new_return_type_parts.push(TAtomic::Mixed(TMixed::new()));
    }
}

fn expand_global_reference(
    selector: &TGlobalReferenceSelector,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
    new_return_type_parts: &mut Vec<TAtomic>,
) {
    let (constant, constants) = match selector {
        TGlobalReferenceSelector::Identifier(name) => (codebase.constants.get_key_value(name), None),
        TGlobalReferenceSelector::Fallback { name, fallback } => {
            (codebase.constants.get_key_value(name).or_else(|| codebase.constants.get_key_value(fallback)), None)
        }
        _ => (None, Some(&codebase.constants)),
    };

    for (constant_name, constant) in
        constant.into_iter().chain(constants.into_iter().flat_map(|constants| constants.iter()))
    {
        if !selector.matches(*constant_name) {
            continue;
        }

        let Some(_guard) = ConstantExpansionGuard::try_new(empty_word(), *constant_name) else {
            new_return_type_parts.push(TAtomic::Mixed(TMixed::new()));
            continue;
        };

        let inferred_type = constant.inferred_type.as_ref().map(|inferred_type| {
            let mut inferred_type = inferred_type.clone();
            expand_union(codebase, &mut inferred_type, options);
            inferred_type
        });

        if let Some(inferred_type) = inferred_type.filter(|inferred_type| !inferred_type.is_mixed()) {
            new_return_type_parts.extend(inferred_type.types.into_owned());
        } else if let Some(type_metadata) = constant.type_metadata.as_ref() {
            let mut constant_type = type_metadata.type_union.clone();
            expand_union(codebase, &mut constant_type, options);
            new_return_type_parts.extend(constant_type.types.into_owned());
        } else {
            new_return_type_parts.push(TAtomic::Mixed(TMixed::new()));
        }
    }

    if new_return_type_parts.is_empty() {
        new_return_type_parts.push(TAtomic::Mixed(TMixed::new()));
    }
}

fn expand_object(object: &mut TObject, codebase: &CodebaseMetadata, options: &TypeExpansionOptions) {
    resolve_special_class_names(object, codebase, options);

    if let TObject::Named(named) = object
        && let Some(intersection_types) = named.intersection_types.as_deref_mut()
    {
        for intersection_type in intersection_types {
            if let TAtomic::Object(intersection_object) = intersection_type {
                resolve_special_class_names(intersection_object, codebase, options);
            }
        }
    }

    let TObject::Named(named) = object else {
        return;
    };

    if named.type_parameters.is_some()
        && !named.is_this
        && !named.is_static
        && let Some(index) = named.intersection_types.as_deref().and_then(|intersections| {
            intersections.iter().position(|intersection| {
                matches!(intersection, TAtomic::Object(TObject::Named(member))
                    if member.type_parameters.is_none()
                        && codebase.is_instance_of(member.name.as_bytes(), named.name.as_bytes())
                        && !member.name.as_bytes().eq_ignore_ascii_case(named.name.as_bytes())
                        && codebase.get_class_like_by_name(member.name).is_some_and(|metadata| !metadata.template_types.is_empty()))
            })
        })
        && let Some(mut intersections) = named.intersection_types.take()
        && let TAtomic::Object(TObject::Named(mut descendant)) = intersections.remove(index)
    {
        intersections.insert(0, TAtomic::Object(TObject::Named(std::mem::replace(named, TNamedObject::new(descendant.name)))));
        descendant.intersection_types = Some(intersections);
        *named = descendant;
    }

    let mut class_metadata = codebase.get_class_like_by_name(named.name);

    // A trait is not a type: `self` in a trait method names the class using the trait.
    if let Some(self_class) = options.self_class
        && class_metadata.is_some_and(|metadata| metadata.kind.is_trait())
        && codebase.class_uses_trait(self_class.as_bytes(), named.name.as_bytes())
    {
        named.name = self_class;
        class_metadata = codebase.get_class_like_by_name(self_class);
    }

    if named.intersection_types.is_none()
        && let Some(class_metadata) = class_metadata
        && class_metadata.kind.is_enum()
    {
        *object = TObject::new_enum(class_metadata.original_name);
        return;
    }

    let has_params = named.type_parameters.as_ref().is_some_and(|p| !p.is_empty());
    let has_required_intersections =
        class_metadata.map(|m| !m.require_extends.is_empty() || !m.require_implements.is_empty()).unwrap_or(false);
    let needs_default_params = !has_params && class_metadata.map(|m| !m.template_types.is_empty()).unwrap_or(false);

    if !has_params && !has_required_intersections && !needs_default_params {
        return;
    }

    let Some(_guard) = ObjectParamsExpansionGuard::try_new(named.name) else {
        return;
    };

    if has_required_intersections && let Some(class_metadata) = class_metadata {
        for &required in class_metadata.require_extends.iter().chain(&class_metadata.require_implements) {
            named.add_intersection_type(TAtomic::Object(TObject::Named(TNamedObject::new(required))));
        }
    }

    expand_or_fill_type_parameters(named, class_metadata, codebase, options);
}

fn resolve_generic_static_type(
    object: &TObject,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> Option<TGenericParameter> {
    let StaticClassType::Generic(parameter) = &options.static_class_type else {
        return None;
    };
    let TObject::Named(named) = object else {
        return None;
    };

    let resolves_to_parameter = |member: &TNamedObject| {
        !matches!(classify_special_class_name(member.name.as_bytes()), SpecialClassName::None)
            || ((member.is_static || member.is_this)
                && generic_parameter_can_resolve_static(parameter, member.name, codebase))
    };

    let mut parameter = parameter.clone();
    if resolves_to_parameter(named) {
        for intersection in named.intersection_types.iter().flat_map(|types| types.iter()) {
            parameter.add_intersection_type(intersection.clone());
        }

        return Some(parameter);
    }

    let intersections = named.intersection_types.as_deref()?;
    let static_index = intersections.iter().position(
        |intersection| matches!(intersection, TAtomic::Object(TObject::Named(member)) if resolves_to_parameter(member)),
    )?;

    let root = TAtomic::Object(TObject::Named(TNamedObject { intersection_types: None, ..named.clone() }));
    let others = intersections.iter().enumerate().filter(|(index, _)| *index != static_index).map(|(_, member)| member);
    for member in std::iter::once(&root).chain(others) {
        let implied = matches!(
            member,
            TAtomic::Object(TObject::Named(member)) if generic_parameter_can_resolve_static(&parameter, member.name, codebase)
        );

        if !implied {
            parameter.add_intersection_type(member.clone());
        }
    }

    Some(parameter)
}

fn generic_parameter_can_resolve_static(
    parameter: &TGenericParameter,
    expected_class: Word,
    codebase: &CodebaseMetadata,
) -> bool {
    parameter.constraint.types.iter().any(|atomic| match atomic {
        TAtomic::Object(TObject::Named(object)) => {
            codebase.is_instance_of(object.name.as_bytes(), expected_class.as_bytes())
                || object.intersection_types.iter().flat_map(|types| types.iter()).any(|intersection| {
                    matches!(intersection, TAtomic::Object(TObject::Named(member)) if codebase.is_instance_of(member.name.as_bytes(), expected_class.as_bytes()))
                })
        }
        TAtomic::Object(TObject::Enum(object)) => {
            codebase.is_instance_of(object.name.as_bytes(), expected_class.as_bytes())
        }
        TAtomic::GenericParameter(parameter) => {
            generic_parameter_can_resolve_static(parameter, expected_class, codebase)
        }
        _ => false,
    })
}

/// Classifies a class-like name as one of the PHP "special" tokens that require
/// resolution against the expansion options. The check is case-insensitive but
/// avoids the (relatively expensive) `ascii_lowercase_word` interning step on
/// the common path where the input is not a special name at all.
#[derive(Copy, Clone, Eq, PartialEq)]
enum SpecialClassName {
    None,
    SelfType,
    Static,
    Parent,
    This,
}

#[inline]
fn classify_special_class_name(name: &[u8]) -> SpecialClassName {
    match name.len() {
        4 => {
            if name.eq_ignore_ascii_case(b"self") {
                SpecialClassName::SelfType
            } else {
                SpecialClassName::None
            }
        }
        5 => {
            if name == b"$this" || name.eq_ignore_ascii_case(b"$this") {
                SpecialClassName::This
            } else {
                SpecialClassName::None
            }
        }
        6 => {
            if name.eq_ignore_ascii_case(b"static") {
                SpecialClassName::Static
            } else if name.eq_ignore_ascii_case(b"parent") {
                SpecialClassName::Parent
            } else {
                SpecialClassName::None
            }
        }
        _ => SpecialClassName::None,
    }
}

/// Resolves `static`, `$this`, `self`, and `parent` to their concrete class names.
fn resolve_special_class_names(object: &mut TObject, codebase: &CodebaseMetadata, options: &TypeExpansionOptions) {
    let TObject::Named(named) = object else {
        return;
    };

    let special = classify_special_class_name(named.name.as_bytes());
    if matches!(special, SpecialClassName::None) && !named.is_static && !named.is_this {
        return;
    }

    let needs_static_resolution = matches!(special, SpecialClassName::Static | SpecialClassName::This) || named.is_this;

    if needs_static_resolution && let StaticClassType::Object(TObject::Enum(static_enum)) = &options.static_class_type {
        *object = TObject::Enum(static_enum.clone());
        return;
    }

    // A pre-bound `static` type also rebinds to an enum receiver, but only when
    // the receiver is compatible: an instance of the named class, or reaching it
    // through `@mixin` tags.
    if matches!(special, SpecialClassName::None)
        && named.is_static
        && let StaticClassType::Object(TObject::Enum(static_enum)) = &options.static_class_type
        && (codebase.is_instance_of(static_enum.name.as_bytes(), named.name.as_bytes())
            || (options.allow_mixin_static_rebind && reaches_through_mixins(static_enum.name, named.name, codebase)))
    {
        *object = TObject::Enum(static_enum.clone());
        return;
    }

    let TObject::Named(named) = object else {
        return;
    };

    let was_this = named.is_this;
    match special {
        SpecialClassName::Static | SpecialClassName::This => {
            resolve_static_type(named, was_this, false, codebase, options)
        }
        SpecialClassName::SelfType => {
            if let Some(self_class) = options.self_class {
                named.name = self_class;
            }
        }
        SpecialClassName::Parent => {
            if let Some(self_class) = options.self_class
                && let Some(class_metadata) = codebase.get_class_like_by_name(self_class)
                && let Some(parent) = class_metadata.direct_parent_class
            {
                named.name = parent;
            }
        }
        SpecialClassName::None if named.is_static => resolve_static_type(named, was_this, true, codebase, options),
        SpecialClassName::None => {}
    }
}

/// Resolves a `static` or `$this` type to a named object using the static class type from options.
///
/// `is_this_type`: true when the original type was `$this` (same instance), false for `static`.
/// `check_compatibility`: when true, verifies the static type is compatible before resolving.
fn resolve_static_type(
    named: &mut TNamedObject,
    is_this_type: bool,
    check_compatibility: bool,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) {
    match &options.static_class_type {
        StaticClassType::Exact(static_class)
            if !check_compatibility
                || (!is_this_type && codebase.is_instance_of(static_class.as_bytes(), named.name.as_bytes())) =>
        {
            use_own_template_bounds(named, *static_class, codebase);
            named.name =
                codebase.get_class_like_by_name(*static_class).map_or(*static_class, |meta| meta.original_name);
            named.is_static = false;
            named.is_this = false;
        }
        StaticClassType::Object(TObject::Named(static_obj)) => {
            // When `check_compatibility` is false, `named.name` is the literal
            // `static`/`$this` keyword rather than a class name, so no
            // compatibility or mixin-reachability question arises.
            let mut crosses_mixin = false;
            if check_compatibility
                && !codebase.is_instance_of(static_obj.name.as_bytes(), named.name.as_bytes())
                && !intersection_object_names(static_obj)
                    .any(|name| codebase.is_instance_of(name.as_bytes(), named.name.as_bytes()))
            {
                crosses_mixin = options.allow_mixin_static_rebind
                    && (reaches_through_mixins(static_obj.name, named.name, codebase)
                        || intersection_object_names(static_obj)
                            .any(|name| reaches_through_mixins(name, named.name, codebase)));

                if !crosses_mixin {
                    return;
                }
            }

            if let Some(intersections) = &static_obj.intersection_types {
                named.intersection_types.get_or_insert_with(Box::default).extend(intersections.iter().cloned());
            }

            // When the receiver reaches the declaring class through `@mixin`, the
            // declaring class's type parameters do not apply to it; the receiver's
            // own parameters (if any) are the correct ones.
            if crosses_mixin
                || (static_obj.type_parameters.is_some() && should_use_static_type_params(named, static_obj, codebase))
            {
                named.type_parameters.clone_from(&static_obj.type_parameters);
            } else {
                use_own_template_bounds(named, static_obj.name, codebase);
            }

            named.name = static_obj.name;
            let effectively_final = is_effectively_final(codebase.get_class_like_by_name(static_obj.name), options);
            named.is_static = !effectively_final && (static_obj.is_static || crosses_mixin);
            named.is_this = named.is_static && is_this_type;
        }
        StaticClassType::Name(static_class)
            if (!check_compatibility || codebase.is_instance_of(static_class.as_bytes(), named.name.as_bytes())) =>
        {
            use_own_template_bounds(named, *static_class, codebase);
            let class_metadata = codebase.get_class_like_by_name(*static_class);
            named.name = class_metadata.map_or(*static_class, |meta| meta.original_name);
            let effectively_final = is_effectively_final(class_metadata, options);
            named.is_static = !effectively_final;
            named.is_this = !effectively_final && is_this_type;
        }
        _ => {}
    }
}

/// Replaces the type arguments of a class with the template bounds of the subclass `static` resolves to.
fn use_own_template_bounds(named: &mut TNamedObject, static_class: Word, codebase: &CodebaseMetadata) {
    if named.type_parameters.is_none() || named.name.as_bytes().eq_ignore_ascii_case(static_class.as_bytes()) {
        return;
    }

    let written = codebase.get_class_like_by_name(named.name);
    let arguments = named.type_parameters.take().unwrap_or_default();
    named.type_parameters = codebase.get_class_like_by_name(static_class).and_then(|metadata| {
        let bindings = written.and_then(|written| {
            metadata.template_extended_parameters.get(&written.name).map(|bindings| (written, bindings))
        });

        (!metadata.template_types.is_empty()).then(|| {
            metadata
                .template_types
                .iter()
                .map(|(template_name, template)| {
                    bindings
                        .and_then(|(written, bindings)| {
                            let index = written.template_types.keys().position(|written_template| {
                                bindings.get(written_template).is_some_and(|binding| {
                                    matches!(
                                        binding.types.as_ref(),
                                        [TAtomic::GenericParameter(parameter)]
                                            if parameter.parameter_name == *template_name
                                                && parameter.defining_entity == GenericParent::ClassLike(metadata.name)
                                    )
                                })
                            })?;

                            arguments.get(index).filter(|argument| !argument.from_template_fallback()).cloned()
                        })
                        .unwrap_or_else(|| template.constraint.clone())
                })
                .collect()
        })
    });
}

/// Checks whether a class is effectively final for the purpose of `$this`/`static` resolution.
///
/// A class is effectively final when it cannot be extended, meaning `static` === `self`:
///
/// - The class is declared `final`
/// - The class is anonymous
/// - The method is declared `final`
fn is_effectively_final(class_metadata: Option<&ClassLikeMetadata>, options: &TypeExpansionOptions) -> bool {
    options.function_is_final || class_metadata.is_some_and(|meta| meta.name_span.is_none() || meta.flags.is_final())
}

/// Iterates the class names of an object's intersection types.
fn intersection_object_names(obj: &TNamedObject) -> impl Iterator<Item = Word> {
    obj.intersection_types
        .iter()
        .flat_map(|types| types.iter())
        .filter_map(|t| if let TAtomic::Object(obj) = t { obj.get_name() } else { None })
}

/// Checks whether `class_name` reaches `target_name` through a chain of `@mixin`
/// tags. Methods pulled in via `@mixin` have their `static` return types pre-bound
/// to the mixin class, so rebinding them to the class carrying the tag must treat
/// that class as compatible.
fn reaches_through_mixins(class_name: Word, target_name: Word, codebase: &CodebaseMetadata) -> bool {
    let Some(metadata) = codebase.get_class_like_by_name(class_name) else {
        return false;
    };

    // Direct mixins cover the overwhelmingly common case; the walk only
    // descends into (and only allocates for) mixins that are chained.
    let mut visited = HashSet::with_hasher(FixedState::with_seed(0));
    let mut stack = Vec::new();
    let mut current = metadata;
    loop {
        for (mixin_name, mixin_metadata) in direct_mixins(current, codebase) {
            if codebase.is_instance_of(mixin_name.as_bytes(), target_name.as_bytes()) {
                return true;
            }

            if let Some(mixin_metadata) = mixin_metadata
                && !mixin_metadata.mixins.is_empty()
                && visited.insert(mixin_name)
            {
                stack.push(mixin_metadata);
            }
        }

        let Some(next) = stack.pop() else {
            return false;
        };
        current = next;
    }
}

/// Iterates the classes directly named by a class's `@mixin` tags, along with
/// their metadata if known. A generic-parameter mixin (`@mixin T`) names its
/// classes through the template constraint.
fn direct_mixins<'ctx>(
    metadata: &'ctx ClassLikeMetadata,
    codebase: &'ctx CodebaseMetadata,
) -> impl Iterator<Item = (Word, Option<&'ctx ClassLikeMetadata>)> {
    metadata.mixins.iter().flat_map(|mixin| mixin.type_union.types.as_ref().iter()).flat_map(move |mixin_type| {
        let atomics = match mixin_type {
            TAtomic::GenericParameter(TGenericParameter { constraint, .. }) => constraint.types.as_ref(),
            other => std::slice::from_ref(other),
        };

        atomics.iter().filter_map(move |atomic| {
            let mixin_name = atomic.get_object_or_enum_name()?;
            Some((mixin_name, codebase.get_class_like_by_name(mixin_name)))
        })
    })
}

/// Returns true if we should use the static object's type parameters instead of the current ones.
/// This is true when current params are None or came from omitted/defaulted template arguments.
fn should_use_static_type_params(named: &TNamedObject, static_obj: &TNamedObject, codebase: &CodebaseMetadata) -> bool {
    let Some(current_params) = &named.type_parameters else {
        return true;
    };

    let Some(class_metadata) =
        codebase.get_class_like_by_name(named.name).or_else(|| codebase.get_class_like_by_name(static_obj.name))
    else {
        return false;
    };

    let templates = &class_metadata.template_types;

    current_params.len() == templates.len() && current_params.iter().all(TUnion::from_template_fallback)
}

/// Expands existing type parameters and fills omitted arguments.
fn expand_or_fill_type_parameters(
    named: &mut TNamedObject,
    class_metadata: Option<&ClassLikeMetadata>,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) {
    if let Some(class_metadata) = class_metadata {
        let template_count = class_metadata.template_types.len();
        let supplied_count = named.type_parameters.as_ref().map_or(0, |parameters| parameters.len());

        if supplied_count < template_count {
            let mut params = named.type_parameters.take().unwrap_or_default().into_vec();
            params.extend(
                class_metadata
                    .template_types
                    .values()
                    .skip(supplied_count)
                    .map(|template| template.default.as_ref().unwrap_or(&template.constraint).clone()),
            );

            let mut bound_by_ancestor = vec![false; template_count];
            for ancestor in named.intersection_types.iter().flat_map(|types| types.iter()) {
                let TAtomic::Object(TObject::Named(ancestor)) = ancestor else {
                    continue;
                };

                let (Some(ancestor_arguments), Some(ancestor_metadata)) =
                    (ancestor.get_type_parameters(), codebase.get_class_like_by_name(ancestor.name))
                else {
                    continue;
                };

                let Some(extended) = class_metadata.template_extended_parameters.get(&ancestor_metadata.name) else {
                    continue;
                };

                for ((ancestor_template, _), argument) in
                    ancestor_metadata.template_types.iter().zip(ancestor_arguments)
                {
                    if let Some(bound) = extended.get(ancestor_template)
                        && let [TAtomic::GenericParameter(parameter)] = bound.types.as_ref()
                        && parameter.defining_entity == GenericParent::ClassLike(class_metadata.name)
                        && let Some(index) = class_metadata.get_template_index_for_name(parameter.parameter_name)
                        && index >= supplied_count
                    {
                        params[index] = argument.clone();
                        bound_by_ancestor[index] = true;
                    }
                }
            }

            // A default may name any template of the class, before or after it: resolve them against
            // each other until they settle, one round per template at most.
            for _ in 0..template_count {
                if !params[supplied_count..].iter().any(TUnion::has_template_types) {
                    break;
                }

                let mut arguments = TemplateResult::default();
                for (parameter_name, argument) in class_metadata.template_types.keys().zip(&params) {
                    arguments.add_lower_bound(
                        *parameter_name,
                        GenericParent::ClassLike(class_metadata.name),
                        argument.clone(),
                    );
                }

                let mut changed = false;
                for filled in params[supplied_count..].iter_mut().filter(|filled| filled.has_template_types()) {
                    let resolved = inferred_type_replacer::replace(filled, &arguments, codebase);
                    if resolved != *filled {
                        *filled = resolved;
                        changed = true;
                    }
                }

                if !changed {
                    break;
                }
            }

            for ((filled, template), _) in params[supplied_count..]
                .iter_mut()
                .zip(class_metadata.template_types.values().skip(supplied_count))
                .zip(&bound_by_ancestor[supplied_count..])
                .filter(|(_, bound)| !**bound)
            {
                if template.default.is_some() {
                    filled.set_from_template_default(true);
                } else {
                    filled.set_from_unspecified_template(true);
                }
            }

            named.type_parameters = Some(params.into_boxed_slice());
        }
    }

    if let Some(params) = &mut named.type_parameters {
        for param in params.iter_mut() {
            expand_union(codebase, param, options);
        }
    }
}

#[must_use]
pub fn get_signature_of_function_like_identifier(
    function_like_identifier: &FunctionLikeIdentifier,
    codebase: &CodebaseMetadata,
) -> Option<TCallableSignature> {
    get_signature_of_function_like_identifier_with_options(function_like_identifier, codebase, false)
}

/// Builds a callable signature without eagerly expanding types that depend on one of its
/// parameters.
///
/// This is used for first-class and partial callables, where the concrete argument is only
/// available when the resulting callable is invoked.
#[must_use]
pub fn get_parameter_dependent_signature_of_function_like_identifier(
    function_like_identifier: &FunctionLikeIdentifier,
    codebase: &CodebaseMetadata,
) -> Option<TCallableSignature> {
    get_signature_of_function_like_identifier_with_options(function_like_identifier, codebase, true)
}

fn get_signature_of_function_like_identifier_with_options(
    function_like_identifier: &FunctionLikeIdentifier,
    codebase: &CodebaseMetadata,
    preserve_parameter_dependencies: bool,
) -> Option<TCallableSignature> {
    let (function_like_metadata, options) = match function_like_identifier {
        FunctionLikeIdentifier::Function(_) => {
            (codebase.get_function_like(function_like_identifier)?, TypeExpansionOptions::default())
        }
        FunctionLikeIdentifier::Closure(name) => (codebase.get_closure(name)?, TypeExpansionOptions::default()),
        FunctionLikeIdentifier::Method(classlike_name, method_name) => (
            codebase.get_declaring_method_by_id(&MethodIdentifier::new(*classlike_name, *method_name))?,
            TypeExpansionOptions {
                self_class: Some(*classlike_name),
                static_class_type: StaticClassType::Name(*classlike_name),
                ..Default::default()
            },
        ),
    };

    let mut signature = get_signature_of_function_like_metadata_with_options(
        function_like_identifier,
        function_like_metadata,
        codebase,
        &options,
        preserve_parameter_dependencies,
    );

    if let FunctionLikeIdentifier::Method(classlike_name, method_name) = function_like_identifier
        && let declaring_class = codebase
            .get_declaring_method_identifier(&MethodIdentifier::new(*classlike_name, *method_name))
            .get_class_name()
        && let Some(declaring_trait) =
            codebase.get_class_like_by_name(declaring_class).filter(|metadata| metadata.kind.is_trait())
    {
        let mut candidate = codebase.get_class_like_by_name(*classlike_name);
        while let Some(candidate_metadata) = candidate
            && !candidate_metadata.direct_trait_names().any(|name| name == declaring_trait.name)
        {
            candidate =
                candidate_metadata.direct_parent_class.and_then(|parent| codebase.get_class_like_by_name(parent));
        }

        if let Some(trait_user) = candidate {
            let rename = |union: &mut TUnion| {
                let mut renamed = false;
                for atomic in union.types.to_mut() {
                    if let TAtomic::Object(TObject::Named(named)) = atomic
                        && named.name.as_bytes().eq_ignore_ascii_case(declaring_trait.name.as_bytes())
                    {
                        named.name = trait_user.original_name;
                        renamed = true;
                    }
                }

                if renamed {
                    expand_union(codebase, union, &options);
                }
            };

            for parameter in signature.get_parameters_mut() {
                if let Some(parameter_type) = parameter.get_type_signature_mut() {
                    rename(parameter_type);
                }
            }

            if let Some(return_type) = signature.get_return_type_mut() {
                rename(return_type);
            }
        }
    }

    Some(signature)
}

#[must_use]
pub fn get_atomic_of_function_like_identifier(
    function_like_identifier: &FunctionLikeIdentifier,
    codebase: &CodebaseMetadata,
) -> Option<TAtomic> {
    let signature = get_signature_of_function_like_identifier(function_like_identifier, codebase)?;

    Some(TAtomic::Callable(TCallable::Signature(signature)))
}

#[must_use]
pub fn get_signature_of_function_like_metadata(
    function_like_identifier: &FunctionLikeIdentifier,
    function_like_metadata: &FunctionLikeMetadata,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> TCallableSignature {
    get_signature_of_function_like_metadata_with_options(
        function_like_identifier,
        function_like_metadata,
        codebase,
        options,
        function_like_identifier.is_closure(),
    )
}

fn get_signature_of_function_like_metadata_with_options(
    function_like_identifier: &FunctionLikeIdentifier,
    function_like_metadata: &FunctionLikeMetadata,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
    preserve_parameter_dependencies: bool,
) -> TCallableSignature {
    let options = &TypeExpansionOptions { preserve_parameter_dependencies, ..options.clone() };
    let parameters: Vec<_> = function_like_metadata
        .parameters
        .iter()
        .map(|parameter_metadata| {
            let type_signature = if let Some(t) = parameter_metadata.get_type_metadata() {
                let mut t = t.type_union.clone();
                expand_union(codebase, &mut t, options);
                Some(Arc::new(t))
            } else {
                None
            };

            TCallableParameter::new(
                type_signature,
                parameter_metadata.flags.is_by_reference(),
                parameter_metadata.flags.is_variadic(),
                parameter_metadata.flags.has_default(),
            )
            .with_name(Some(*parameter_metadata.get_name()))
            .with_out_type(parameter_metadata.out_type.as_ref().map(|ty| {
                let mut ty = ty.type_union.clone();
                expand_union(codebase, &mut ty, options);
                Arc::new(ty)
            }))
            .with_closure_this_type(parameter_metadata.closure_this_type.as_ref().map(|ty| {
                let mut ty = ty.type_union.clone();
                expand_union(codebase, &mut ty, options);
                Arc::new(ty)
            }))
        })
        .collect();

    let return_type = if let Some(type_metadata) = function_like_metadata.return_type_metadata.as_ref() {
        let mut return_type = type_metadata.type_union.clone();
        expand_union(codebase, &mut return_type, options);
        Some(Arc::new(return_type))
    } else {
        None
    };

    let is_closure = matches!(function_like_identifier, FunctionLikeIdentifier::Closure(_));
    TCallableSignature::new(function_like_metadata.flags.is_pure(), is_closure)
        .with_parameters(parameters)
        .with_return_type(return_type)
        .with_source(Some(*function_like_identifier))
        .with_static(is_closure && function_like_metadata.flags.is_static())
}

#[must_use]
pub fn contains_parameter_variable(ttype: &impl TType) -> bool {
    ttype.any_child_node(|node| {
        matches!(
            node,
            TypeRef::Atomic(TAtomic::Variable(variable))
                if !variable.as_bytes().eq_ignore_ascii_case(b"$this")
        )
    })
}

#[cold]
fn expand_key_of(
    return_type_key_of: &TKeyOf,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> Vec<TAtomic> {
    let mut target_type = return_type_key_of.get_target_type().clone();
    expand_union(codebase, &mut target_type, options);

    let Some(new_return_types) = TKeyOf::get_key_of_targets(&target_type.types, codebase, false) else {
        return vec![TAtomic::Derived(TDerived::KeyOf(return_type_key_of.clone()))];
    };

    new_return_types.types.into_owned()
}

#[cold]
fn expand_value_of(
    return_type_value_of: &TValueOf,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> Vec<TAtomic> {
    let mut target_type = return_type_value_of.get_target_type().clone();
    expand_union(codebase, &mut target_type, options);

    let Some(mut new_return_types) = TValueOf::get_value_of_targets(&target_type.types, codebase, false) else {
        return vec![TAtomic::Derived(TDerived::ValueOf(return_type_value_of.clone()))];
    };

    if new_return_types.is_expandable() {
        let _guard = match target_type.types.as_ref() {
            [TAtomic::Object(TObject::Enum(TEnum { name, case: Some(case) }))] => {
                match ConstantExpansionGuard::try_new(*name, *case) {
                    Some(guard) => Some(guard),
                    None => return vec![TAtomic::Mixed(TMixed::new())],
                }
            }
            _ => None,
        };

        expand_union(codebase, &mut new_return_types, options);
    }

    new_return_types.types.into_owned()
}

#[cold]
fn expand_index_access(
    return_type_index_access: &TIndexAccess,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> Vec<TAtomic> {
    let mut target_type = return_type_index_access.get_target_type().clone();
    expand_union(codebase, &mut target_type, options);

    let mut index_type = return_type_index_access.get_index_type().clone();
    expand_union(codebase, &mut index_type, options);

    if index_type.types.iter().any(|atomic| {
        matches!(atomic, TAtomic::GenericParameter(TGenericParameter { defining_entity: GenericParent::ArrayKey, .. }))
    }) {
        return vec![TAtomic::Derived(TDerived::IndexAccess(TIndexAccess::new(target_type, index_type)))];
    }

    let Some(new_return_types) =
        TIndexAccess::get_indexed_access_result(&target_type.types, &index_type.types, codebase, false)
    else {
        return vec![TAtomic::Derived(TDerived::IndexAccess(return_type_index_access.clone()))];
    };

    new_return_types.types.into_owned()
}

#[cold]
fn expand_new(new_type: &TNew, codebase: &CodebaseMetadata, options: &TypeExpansionOptions) -> Vec<TAtomic> {
    let mut target_type = new_type.get_target_type().clone();
    expand_union(codebase, &mut target_type, options);

    let Some(new_return_types) = TNew::get_new_targets(&target_type.types, codebase) else {
        return vec![TAtomic::Derived(TDerived::New(new_type.clone()))];
    };

    new_return_types.types.into_owned()
}

#[cold]
fn expand_template_type(
    template_type: &TTemplateType,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> Vec<TAtomic> {
    let mut expanded = template_type.clone();
    expand_union(codebase, expanded.get_object_mut(), options);
    expand_union(codebase, expanded.get_class_name_mut(), options);
    expand_union(codebase, expanded.get_template_name_mut(), options);

    let Some(resolved) = expanded.resolve(codebase) else {
        return vec![TAtomic::Mixed(TMixed::new())];
    };

    resolved.types.into_owned()
}

#[cold]
fn expand_int_mask(int_mask: &TIntMask, codebase: &CodebaseMetadata, options: &TypeExpansionOptions) -> Vec<TAtomic> {
    let mut literal_values = Vec::new();

    for value in int_mask.get_values() {
        let mut expanded = value.clone();
        expand_union(codebase, &mut expanded, options);

        if let Some(int_val) = expanded.get_single_literal_int_value() {
            literal_values.push(int_val);
        }
    }

    if literal_values.is_empty() {
        return vec![TAtomic::Scalar(TScalar::int())];
    }

    mask_combinations(&literal_values)
}

#[cold]
fn expand_int_mask_of(
    int_mask_of: &TIntMaskOf,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> Vec<TAtomic> {
    let mut target = int_mask_of.get_target_type().clone();
    expand_union(codebase, &mut target, options);

    let mut literal_values = Vec::new();
    for atomic in target.types.iter() {
        if let Some(int_val) = atomic.get_literal_int_value() {
            literal_values.push(int_val);
        }
    }

    if literal_values.is_empty() {
        return vec![TAtomic::Scalar(TScalar::int())];
    }

    mask_combinations(&literal_values)
}

fn mask_combinations(literal_values: &[i64]) -> Vec<TAtomic> {
    let generalization_limit = usize::from(combiner::CombinerOptions::default().integer_combination_threshold) + 1;
    let mut combinations = TIntMask::calculate_smallest_mask_combinations(literal_values, generalization_limit);

    // Too many combinations to list: give the range they span. With only non-negative flags that is from `0`
    // to all of them set; negative flags are already listed in full.
    if combinations.len() >= generalization_limit {
        let (minimum, maximum) = if literal_values.iter().all(|value| *value >= 0) {
            (0, literal_values.iter().fold(0, |mask, value| mask | value))
        } else {
            TIntMask::calculate_mask_combinations(literal_values)
                .into_iter()
                .chain(std::iter::once(0))
                .fold((i64::MAX, i64::MIN), |(minimum, maximum), value| (minimum.min(value), maximum.max(value)))
        };

        return vec![TAtomic::Scalar(TScalar::Integer(TInteger::from_bounds(Some(minimum), Some(maximum))))];
    }

    if !combinations.contains(&0) {
        combinations.push(0);
    }

    combinations.into_iter().map(|v| TAtomic::Scalar(TScalar::literal_int(v))).collect()
}

#[cold]
fn expand_properties_of(
    properties_of: &TPropertiesOf,
    codebase: &CodebaseMetadata,
    options: &TypeExpansionOptions,
) -> Vec<TAtomic> {
    let unexpanded = TAtomic::Derived(TDerived::PropertiesOf(properties_of.clone()));
    let Some(_guard) = PropertiesOfExpansionGuard::try_new(unexpanded.get_id()) else {
        return vec![unexpanded];
    };

    let mut target_type = properties_of.get_target_type().clone();
    expand_union(codebase, &mut target_type, options);

    let Some(mut keyed_array) =
        TPropertiesOf::get_properties_of_targets(&target_type.types, codebase, properties_of.visibility(), false)
    else {
        return vec![unexpanded];
    };

    let mut skip_keyed_array = false;
    let mut expanded_parts = vec![];
    expand_atomic(&mut keyed_array, codebase, options, &mut skip_keyed_array, &mut expanded_parts);
    if skip_keyed_array {
        expanded_parts
    } else {
        expanded_parts.push(keyed_array);
        expanded_parts
    }
}

#[cold]
fn expand_alias(alias: &TAlias, codebase: &CodebaseMetadata, options: &TypeExpansionOptions) -> Vec<TAtomic> {
    let class_name = codebase
        .get_class_like(alias.get_class_name().as_bytes())
        .map_or(alias.get_class_name(), |class_like| class_like.original_name);
    let alias_name = alias.get_alias_name();

    // Check for cycle using the HashSet
    let is_cycle = EXPANDING_ALIASES.with(|set| set.borrow().contains(&(class_name, alias_name)));

    if is_cycle {
        return vec![TAtomic::Alias(alias.clone())];
    }

    let mut alias = Cow::Borrowed(alias);
    if alias.get_parameters().is_some() {
        for parameter in alias.to_mut().get_parameters_mut().into_iter().flatten() {
            expand_union(codebase, parameter, options);
        }
    }

    let Some(mut expanded_union) = alias.instantiate(codebase).map(Cow::into_owned) else {
        return vec![TAtomic::Alias(alias.into_owned())];
    };

    let _guard = AliasExpansionGuard::new(class_name, alias_name);

    // Outside the declaring class and its descendants, its templates mean nothing but their bounds.
    if expanded_union.has_template_types()
        && options
            .self_class
            .is_some_and(|self_class| !codebase.is_instance_of(self_class.as_bytes(), class_name.as_bytes()))
        && let Some(declaring_class) = codebase.get_class_like(class_name.as_bytes())
        && !declaring_class.template_types.is_empty()
    {
        let mut bounds = crate::ttype::template::TemplateResult::default();
        for (name, template) in &declaring_class.template_types {
            bounds.add_lower_bound(*name, template.defining_entity, template.constraint.clone());
        }

        expanded_union = crate::ttype::template::inferred_type_replacer::replace(&expanded_union, &bounds, codebase);
    }

    expand_union(codebase, &mut expanded_union, options);

    expanded_union.types.into_owned()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use mago_allocator::LocalArena;

    use std::borrow::Cow;
    use std::collections::HashSet;
    use std::sync::Arc;

    use mago_database::Database;
    use mago_database::DatabaseReader;
    use mago_database::file::File;

    use mago_names::resolver::NameResolver;

    use mago_syntax::parser::parse_file;
    use mago_word::WordSet;
    use mago_word::ascii_lowercase_word;
    use mago_word::word;

    use crate::metadata::CodebaseMetadata;
    use crate::misc::GenericParent;
    use crate::populator::populate_codebase;
    use crate::reference::SymbolReferences;
    use crate::scanner::scan_program;
    use crate::ttype::atomic::array::TArray;
    use crate::ttype::atomic::array::keyed::TKeyedArray;
    use crate::ttype::atomic::array::list::TList;
    use crate::ttype::atomic::callable::TCallable;
    use crate::ttype::atomic::callable::TCallableSignature;
    use crate::ttype::atomic::callable::parameter::TCallableParameter;
    use crate::ttype::atomic::conditional::TConditional;
    use crate::ttype::atomic::derived::TDerived;
    use crate::ttype::atomic::derived::index_access::TIndexAccess;
    use crate::ttype::atomic::derived::key_of::TKeyOf;
    use crate::ttype::atomic::derived::value_of::TValueOf;
    use crate::ttype::atomic::generic::TGenericParameter;
    use crate::ttype::atomic::iterable::TIterable;
    use crate::ttype::atomic::object::r#enum::TEnum;
    use crate::ttype::atomic::object::named::TNamedObject;
    use crate::ttype::atomic::reference::TReference;
    use crate::ttype::atomic::reference::TReferenceMemberSelector;
    use crate::ttype::atomic::scalar::TScalar;
    use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
    use crate::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
    use crate::ttype::flags::UnionFlags;
    use crate::ttype::get_int;
    use crate::ttype::get_mixed;
    use crate::ttype::get_never;
    use crate::ttype::get_null;
    use crate::ttype::get_string;
    use crate::ttype::get_void;

    fn create_test_codebase(code: &'static str) -> CodebaseMetadata {
        let file = File::ephemeral(Cow::Borrowed(b"code.php"), Cow::Borrowed(code.as_bytes()));
        let config =
            mago_database::DatabaseConfiguration::new(std::path::Path::new("/"), vec![], vec![], vec![], vec![])
                .into_static();
        let database = Database::single(file, config);

        let mut codebase = CodebaseMetadata::new();
        let arena = LocalArena::new();
        for file in database.files() {
            let program = parse_file(&arena, &file);
            assert!(!program.has_errors(), "Parse failed: {:?}", program.errors);
            let resolved_names = NameResolver::new(&arena).resolve(program);
            let program_codebase =
                scan_program(&arena, &file, program, &resolved_names, mago_php_version::PHPVersion::LATEST);

            codebase.extend(program_codebase);
        }

        populate_codebase(&mut codebase, &mut SymbolReferences::new(), WordSet::default(), HashSet::default());

        codebase
    }

    fn options_with_self(self_class: &str) -> TypeExpansionOptions {
        TypeExpansionOptions { self_class: Some(ascii_lowercase_word(self_class.as_bytes())), ..Default::default() }
    }

    fn options_with_static(static_class: &str) -> TypeExpansionOptions {
        TypeExpansionOptions {
            self_class: Some(ascii_lowercase_word(static_class.as_bytes())),
            static_class_type: StaticClassType::Name(ascii_lowercase_word(static_class.as_bytes())),
            ..Default::default()
        }
    }

    fn options_with_static_object(object: TObject) -> TypeExpansionOptions {
        TypeExpansionOptions {
            self_class: object.get_name(),
            static_class_type: StaticClassType::Object(object),
            ..Default::default()
        }
    }

    macro_rules! assert_expands_to {
        ($codebase:expr, $input:expr, $expected:expr) => {
            assert_expands_to!($codebase, $input, $expected, &TypeExpansionOptions::default())
        };
        ($codebase:expr, $input:expr, $expected:expr, $options:expr) => {{
            let mut actual = $input.clone();
            expand_union($codebase, &mut actual, $options);
            assert_eq!(
                actual.types.as_ref(),
                $expected.types.as_ref(),
                "Type expansion mismatch.\nInput: {:?}\nExpected: {:?}\nActual: {:?}",
                $input,
                $expected,
                actual
            );
        }};
    }

    fn make_self_object() -> TUnion {
        TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(word("self")))))
    }

    fn make_static_object() -> TUnion {
        TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(word("static")))))
    }

    fn make_parent_object() -> TUnion {
        TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(word("parent")))))
    }

    fn make_named_object(name: &str) -> TUnion {
        TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(ascii_lowercase_word(name.as_bytes())))))
    }

    #[test]
    fn test_expand_null_type() {
        let codebase = CodebaseMetadata::new();
        let null_type = get_null();
        assert_expands_to!(&codebase, null_type, get_null());
    }

    #[test]
    fn test_expand_void_type() {
        let codebase = CodebaseMetadata::new();
        let void_type = get_void();
        assert_expands_to!(&codebase, void_type, get_void());
    }

    #[test]
    fn test_expand_never_type() {
        let codebase = CodebaseMetadata::new();
        let never_type = get_never();
        assert_expands_to!(&codebase, never_type, get_never());
    }

    #[test]
    fn test_expand_int_type() {
        let codebase = CodebaseMetadata::new();
        let int_type = get_int();
        assert_expands_to!(&codebase, int_type, get_int());
    }

    #[test]
    fn test_expand_mixed_type() {
        let codebase = CodebaseMetadata::new();
        let mixed_type = get_mixed();
        assert_expands_to!(&codebase, mixed_type, get_mixed());
    }

    #[test]
    fn test_expand_keyed_array_with_self_key() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let mut keyed = TKeyedArray::new();
        keyed.parameters = Some((Arc::new(make_self_object()), Arc::new(get_int())));
        let input = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Array(TArray::Keyed(keyed)) = &actual.types[0]
            && let Some((key, _)) = &keyed.parameters
        {
            assert!(key.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_keyed_array_with_self_value() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let mut keyed = TKeyedArray::new();
        keyed.parameters = Some((Arc::new(get_string()), Arc::new(make_self_object())));
        let input = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Array(TArray::Keyed(keyed)) = &actual.types[0]
            && let Some((_, value)) = &keyed.parameters
        {
            assert!(value.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_keyed_array_known_items() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        use crate::ttype::atomic::array::key::ArrayKey;
        use std::collections::BTreeMap;

        let mut keyed = TKeyedArray::new();
        let mut known_items = BTreeMap::new();
        known_items.insert(ArrayKey::String(word("key")), (false, make_self_object()));
        keyed.known_items = Some(known_items.into());
        let input = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Array(TArray::Keyed(keyed)) = &actual.types[0]
            && let Some(items) = &keyed.known_items
        {
            let (_, item_type) = items.get(&ArrayKey::String(word("key"))).unwrap();
            assert!(item_type.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_list_with_self_element() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let list = TList::new(Arc::new(make_self_object()));
        let input = TUnion::from_atomic(TAtomic::Array(TArray::List(list)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Array(TArray::List(list)) = &actual.types[0] {
            assert!(list.element_type.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_list_known_elements() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        use std::collections::BTreeMap;

        let mut list = TList::new(Arc::new(get_mixed()));
        let mut known_elements = BTreeMap::new();
        known_elements.insert(0, (false, make_self_object()));
        list.known_elements = Some(known_elements.into());
        let input = TUnion::from_atomic(TAtomic::Array(TArray::List(list)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Array(TArray::List(list)) = &actual.types[0]
            && let Some(elements) = &list.known_elements
        {
            let (_, element_type) = elements.get(&0).unwrap();
            assert!(element_type.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_nested_array() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let inner_list = TList::new(Arc::new(make_self_object()));
        let inner_array = TUnion::from_atomic(TAtomic::Array(TArray::List(inner_list)));

        let mut outer = TKeyedArray::new();
        outer.parameters = Some((Arc::new(make_self_object()), Arc::new(inner_array)));
        let input = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(outer)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Array(TArray::Keyed(keyed)) = &actual.types[0]
            && let Some((key, value)) = &keyed.parameters
        {
            assert!(key.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
            if let TAtomic::Array(TArray::List(inner)) = &value.types[0] {
                assert!(inner.element_type.types.iter().any(|t| {
                    if let TAtomic::Object(TObject::Named(named)) = t {
                        named.name == ascii_lowercase_word(b"foo")
                    } else {
                        false
                    }
                }));
            }
        }
    }

    #[test]
    fn test_expand_empty_array() {
        let codebase = CodebaseMetadata::new();
        let keyed = TKeyedArray::new();
        let input = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed.clone())));
        let expected = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));
        assert_expands_to!(&codebase, input, expected);
    }

    #[test]
    fn test_expand_non_empty_list() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let mut list = TList::new(Arc::new(make_self_object()));
        list.non_empty = true;
        let input = TUnion::from_atomic(TAtomic::Array(TArray::List(list)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Array(TArray::List(list)) = &actual.types[0] {
            assert!(list.non_empty);
            assert!(list.element_type.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_self_to_class_name() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = make_self_object();
        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t {
                named.name == ascii_lowercase_word(b"foo")
            } else {
                false
            }
        }));
    }

    #[test]
    fn test_expand_static_to_class_name() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = make_static_object();
        let options = options_with_static("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t { named.name == word("Foo") } else { false }
        }));
    }

    #[test]
    fn test_expand_static_with_object_type() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = make_static_object();
        let static_obj = TObject::Named(TNamedObject::new(ascii_lowercase_word(b"foo")));
        let options = options_with_static_object(static_obj);
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t {
                named.name == ascii_lowercase_word(b"foo") && !named.is_static && !named.is_this
            } else {
                false
            }
        }));
    }

    #[test]
    fn test_expand_static_replaces_defaulted_type_parameters_with_receiver_parameters() {
        let code = "<?php
            /**
             * @template TKey of array-key
             * @template TValue
             */
            final class Collection {}
        ";
        let codebase = create_test_codebase(code);

        let mut input = TNamedObject::new_static(ascii_lowercase_word(b"collection"));
        let mut default_key = crate::ttype::get_arraykey();
        default_key.set_from_template_default(true);
        let mut default_value = crate::ttype::get_mixed();
        default_value.set_from_template_default(true);
        input.type_parameters = Some(Box::new([default_key, default_value]));

        let receiver = TNamedObject::new_with_type_parameters(
            ascii_lowercase_word(b"collection"),
            Some(vec![crate::ttype::get_int(), crate::ttype::get_string()]),
        );
        let options = options_with_static_object(TObject::Named(receiver));
        let mut actual = TUnion::from_atomic(TAtomic::Object(TObject::Named(input)));
        expand_union(&codebase, &mut actual, &options);

        let TAtomic::Object(TObject::Named(actual)) = &actual.types[0] else {
            panic!("expected a named object");
        };
        let parameters = actual.type_parameters.as_ref().expect("expected type parameters");
        assert_eq!(parameters.as_ref(), &[crate::ttype::get_int(), crate::ttype::get_string()]);
    }

    #[test]
    fn test_expand_static_with_enum_type() {
        let code = "<?php enum Status { case Active; case Inactive; }";
        let codebase = create_test_codebase(code);

        let input = make_static_object();
        let static_enum = TObject::Enum(TEnum::new(ascii_lowercase_word(b"status")));
        let options = options_with_static_object(static_enum);
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| matches!(t, TAtomic::Object(TObject::Enum(_)))));
    }

    #[test]
    fn test_expand_parent_to_parent_class() {
        let code = "<?php
            class BaseClass {}
            class ChildClass extends BaseClass {}
        ";
        let codebase = create_test_codebase(code);

        let input = make_parent_object();
        let options = options_with_self("ChildClass");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t {
                named.name == ascii_lowercase_word(b"baseclass")
            } else {
                false
            }
        }));
    }

    #[test]
    fn test_expand_parent_without_parent_class() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = make_parent_object();
        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t { named.name == word("parent") } else { false }
        }));
    }

    #[test]
    fn test_expand_this_variable() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new_this(word("$this")))));
        let options = options_with_static("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t { named.name == word("Foo") } else { false }
        }));
    }

    #[test]
    fn test_expand_this_with_final_function() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = make_static_object();
        let options = TypeExpansionOptions {
            self_class: Some(ascii_lowercase_word(b"foo")),
            static_class_type: StaticClassType::Name(ascii_lowercase_word(b"foo")),
            function_is_final: true,
            ..Default::default()
        };
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t {
                named.name == word("Foo") && !named.is_this
            } else {
                false
            }
        }));
    }

    #[test]
    fn test_expand_static_to_generic_receiver() {
        let codebase = create_test_codebase("<?php class Base {}");
        let base = ascii_lowercase_word(b"base");
        let parameter = TGenericParameter::new(
            word("T"),
            Arc::new(TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new(base))))),
            GenericParent::ClassLike(word("Consumer")),
        );
        let mut actual = TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new_static(base))));

        expand_union(
            &codebase,
            &mut actual,
            &TypeExpansionOptions {
                self_class: Some(base),
                static_class_type: StaticClassType::Generic(parameter.clone()),
                ..Default::default()
            },
        );

        assert_eq!(actual, TUnion::from_atomic(TAtomic::GenericParameter(parameter)));
    }

    #[test]
    fn test_expand_object_with_type_parameters() {
        let code = "<?php class Container {}";
        let codebase = create_test_codebase(code);

        let named =
            TNamedObject::new_with_type_parameters(ascii_lowercase_word(b"container"), Some(vec![make_self_object()]));
        let input = TUnion::from_atomic(TAtomic::Object(TObject::Named(named)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Object(TObject::Named(named)) = &actual.types[0]
            && let Some(params) = &named.type_parameters
        {
            assert_eq!(params.len(), 1);
            assert!(params[0].types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_object_marks_omitted_type_params_as_unspecified() {
        let code = "<?php
            /** @template T */
            class Container {}
        ";
        let codebase = create_test_codebase(code);

        let named = TNamedObject::new(ascii_lowercase_word(b"container"));
        let input = TUnion::from_atomic(TAtomic::Object(TObject::Named(named)));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        let TAtomic::Object(TObject::Named(named)) = &actual.types[0] else {
            panic!("Expected a named object");
        };
        let parameter = &named.type_parameters.as_ref().expect("Expected a filled type parameter")[0];

        assert!(parameter.is_mixed());
        assert!(parameter.from_unspecified_template());
        assert!(!parameter.from_template_default());
    }

    #[test]
    fn test_expand_object_keeps_declared_template_defaults_concrete() {
        let code = "<?php
            /** @template T = string */
            class Container {}
        ";
        let codebase = create_test_codebase(code);

        let named = TNamedObject::new(ascii_lowercase_word(b"container"));
        let input = TUnion::from_atomic(TAtomic::Object(TObject::Named(named)));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        let TAtomic::Object(TObject::Named(named)) = &actual.types[0] else {
            panic!("Expected a named object");
        };
        let parameter = &named.type_parameters.as_ref().expect("Expected a filled type parameter")[0];

        assert!(parameter.is_string());
        assert!(parameter.from_template_default());
        assert!(!parameter.from_unspecified_template());
    }

    #[test]
    fn test_expand_object_intersection_from_static() {
        let code = "<?php
            interface Stringable {}
            class Foo implements Stringable {}
        ";
        let codebase = create_test_codebase(code);

        let input = make_static_object();

        let mut static_named = TNamedObject::new(ascii_lowercase_word(b"foo"));
        static_named.intersection_types = Some(Box::new(vec![TAtomic::Object(TObject::Named(TNamedObject::new(
            ascii_lowercase_word(b"stringable"),
        )))]));
        let static_obj = TObject::Named(static_named);
        let options = options_with_static_object(static_obj);

        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Object(TObject::Named(named)) = &actual.types[0] {
            assert!(named.intersection_types.is_some());
        }
    }

    #[test]
    fn test_expand_self_without_self_class_option() {
        let codebase = CodebaseMetadata::new();

        let input = make_self_object();
        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t { named.name == word("self") } else { false }
        }));
    }

    #[test]
    fn test_expand_callable_return_type() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let sig = TCallableSignature::new(false, false).with_return_type(Some(Arc::new(make_self_object())));
        let input = TUnion::from_atomic(TAtomic::Callable(TCallable::Signature(sig)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Callable(TCallable::Signature(sig)) = &actual.types[0]
            && let Some(ret) = sig.get_return_type()
        {
            assert!(ret.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_callable_parameter_types() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let param = TCallableParameter::new(Some(Arc::new(make_self_object())), false, false, false);
        let sig = TCallableSignature::new(false, false).with_parameters(vec![param]);
        let input = TUnion::from_atomic(TAtomic::Callable(TCallable::Signature(sig)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Callable(TCallable::Signature(sig)) = &actual.types[0]
            && let Some(param) = sig.get_parameters().first()
            && let Some(param_type) = param.get_type_signature()
        {
            assert!(param_type.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn closure_effects_bind_to_each_trait_consumer() {
        let codebase = create_test_codebase(
            "<?php
            class FirstBase {}
            class SecondBase {}
            trait Factory {
                public function make(): void {
                    $write = /**
                     * @param-out parent $value
                     * @param-closure-this parent $callback
                     */
                    static function (&$value, callable $callback): void {};
                }
            }
            class First extends FirstBase { use Factory; }
            class Second extends SecondBase { use Factory; }
        ",
        );
        let metadata = codebase.function_likes.values().find(|metadata| metadata.kind.is_closure()).unwrap();
        let identifier = FunctionLikeIdentifier::Closure(metadata.name);
        for (class, parent) in [("First", "FirstBase"), ("Second", "SecondBase")] {
            let signature =
                get_signature_of_function_like_metadata(&identifier, metadata, &codebase, &options_with_self(class));
            let expected = codebase.get_class_like_by_name(word(parent)).unwrap().name;
            assert_eq!(signature.get_parameters()[0].get_out_type().unwrap().get_id(), expected);
            assert_eq!(signature.get_parameters()[1].get_closure_this_type().unwrap().get_id(), expected);
        }
        assert_eq!(metadata.parameters[0].out_type.as_ref().unwrap().type_union.get_id(), word("parent"));
    }

    #[test]
    fn test_expand_callable_alias_to_function() {
        let code = "<?php
            function myFunc(): int { return 1; }
        ";
        let codebase = create_test_codebase(code);

        let alias = TCallable::Alias(FunctionLikeIdentifier::Function(ascii_lowercase_word(b"myfunc")));
        let input = TUnion::from_atomic(TAtomic::Callable(alias));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(|t| matches!(t, TAtomic::Callable(TCallable::Signature(_)))));
    }

    #[test]
    fn test_expand_callable_alias_to_method() {
        let code = "<?php
            class Foo {
                public function bar(): int { return 1; }
            }
        ";
        let codebase = create_test_codebase(code);

        let alias = TCallable::Alias(FunctionLikeIdentifier::Method(
            ascii_lowercase_word(b"foo"),
            ascii_lowercase_word(b"bar"),
        ));
        let input = TUnion::from_atomic(TAtomic::Callable(alias));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(|t| matches!(t, TAtomic::Callable(TCallable::Signature(_)))));
    }

    #[test]
    fn test_expand_callable_alias_unknown() {
        let codebase = CodebaseMetadata::new();

        let alias = TCallable::Alias(FunctionLikeIdentifier::Function(word("nonexistent")));
        let input = TUnion::from_atomic(TAtomic::Callable(alias));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(|t| matches!(t, TAtomic::Callable(TCallable::Alias(_)))));
    }

    #[test]
    fn test_expand_closure_signature() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let sig = TCallableSignature::new(false, true).with_return_type(Some(Arc::new(make_self_object())));
        let input = TUnion::from_atomic(TAtomic::Callable(TCallable::Signature(sig)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Callable(TCallable::Signature(sig)) = &actual.types[0]
            && let Some(ret) = sig.get_return_type()
        {
            assert!(ret.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_generic_parameter_constraint() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let generic = TGenericParameter::new(
            word("T"),
            Arc::new(make_self_object()),
            GenericParent::ClassLike(ascii_lowercase_word(b"foo")),
        );
        let input = TUnion::from_atomic(TAtomic::GenericParameter(generic));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::GenericParameter(param) = &actual.types[0] {
            assert!(param.constraint.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_nested_generic_constraint() {
        let code = "<?php class Foo {} class Bar {}";
        let codebase = create_test_codebase(code);

        let container =
            TNamedObject::new_with_type_parameters(ascii_lowercase_word(b"container"), Some(vec![make_self_object()]));
        let constraint = TUnion::from_atomic(TAtomic::Object(TObject::Named(container)));

        let generic = TGenericParameter::new(
            word("T"),
            Arc::new(constraint),
            GenericParent::ClassLike(ascii_lowercase_word(b"bar")),
        );
        let input = TUnion::from_atomic(TAtomic::GenericParameter(generic));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::GenericParameter(param) = &actual.types[0]
            && let TAtomic::Object(TObject::Named(named)) = &param.constraint.types[0]
            && let Some(params) = &named.type_parameters
        {
            assert_eq!(params.len(), 1);
            assert!(params[0].types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_generic_with_intersection() {
        let code = "<?php
            interface Stringable {}
            class Foo {}
        ";
        let codebase = create_test_codebase(code);

        let mut generic = TGenericParameter::new(
            word("T"),
            Arc::new(make_self_object()),
            GenericParent::ClassLike(ascii_lowercase_word(b"foo")),
        );
        generic.intersection_types =
            Some(vec![TAtomic::Object(TObject::Named(TNamedObject::new(ascii_lowercase_word(b"stringable"))))]);
        let input = TUnion::from_atomic(TAtomic::GenericParameter(generic));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::GenericParameter(param) = &actual.types[0] {
            assert!(param.intersection_types.is_some());
            assert!(param.constraint.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_class_string_of_self() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let constraint = Arc::new(TAtomic::Object(TObject::Named(TNamedObject::new(word("self")))));
        let class_string = TClassLikeString::OfType { kind: TClassLikeStringKind::Class, constraint };
        let input = TUnion::from_atomic(TAtomic::Scalar(TScalar::ClassLikeString(class_string)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) = &actual.types[0]
            && let TAtomic::Object(TObject::Named(named)) = constraint.as_ref()
        {
            assert_eq!(named.name, ascii_lowercase_word(b"foo"));
        }
    }

    #[test]
    fn test_expand_class_string_of_static() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let constraint = Arc::new(TAtomic::Object(TObject::Named(TNamedObject::new(word("static")))));
        let class_string = TClassLikeString::OfType { kind: TClassLikeStringKind::Class, constraint };
        let input = TUnion::from_atomic(TAtomic::Scalar(TScalar::ClassLikeString(class_string)));

        let options = options_with_static("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) = &actual.types[0]
            && let TAtomic::Object(TObject::Named(named)) = constraint.as_ref()
        {
            assert_eq!(named.name, word("Foo"));
        }
    }

    #[test]
    fn test_expand_interface_string_of_type() {
        let code = "<?php interface MyInterface {}";
        let codebase = create_test_codebase(code);

        let constraint = Arc::new(TAtomic::Object(TObject::Named(TNamedObject::new(word("self")))));
        let class_string = TClassLikeString::OfType { kind: TClassLikeStringKind::Interface, constraint };
        let input = TUnion::from_atomic(TAtomic::Scalar(TScalar::ClassLikeString(class_string)));

        let options = options_with_self("MyInterface");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { kind, constraint })) =
            &actual.types[0]
        {
            assert!(matches!(kind, TClassLikeStringKind::Interface));
            if let TAtomic::Object(TObject::Named(named)) = constraint.as_ref() {
                assert_eq!(named.name, ascii_lowercase_word(b"myinterface"));
            }
        }
    }

    #[test]
    fn test_expand_member_reference_wildcard_constants() {
        let code = "<?php
            class Foo {
                public const A = 1;
                public const B = 2;
            }
        ";
        let codebase = create_test_codebase(code);

        let reference = TReference::new_member(ascii_lowercase_word(b"foo"), TReferenceMemberSelector::Wildcard);
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_member_reference_wildcard_enum_cases() {
        let code = "<?php
            enum Status {
                case Active;
                case Inactive;
            }
        ";
        let codebase = create_test_codebase(code);

        let reference = TReference::new_member(ascii_lowercase_word(b"status"), TReferenceMemberSelector::Wildcard);
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert_eq!(actual.types.len(), 1);
        assert!(matches!(
            &actual.types[0],
            TAtomic::Object(TObject::Enum(TEnum { name, case: None })) if name.as_bytes().eq_ignore_ascii_case(b"Status")
        ));
    }

    #[test]
    fn test_expand_member_reference_wildcard_enum_cases_and_constants() {
        let code = "<?php
            enum Status {
                case Active;
                case Inactive;
                public const VALUE = 1;
            }
        ";
        let codebase = create_test_codebase(code);

        let reference = TReference::new_member(ascii_lowercase_word(b"status"), TReferenceMemberSelector::Wildcard);
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert_eq!(actual.types.len(), 2);
        assert!(actual.types.iter().any(|t| matches!(
            t,
            TAtomic::Object(TObject::Enum(TEnum { name, case: None })) if name.as_bytes().eq_ignore_ascii_case(b"Status")
        )));
        assert!(actual.types.iter().any(|t| t.get_literal_int_value() == Some(1)));
    }

    #[test]
    fn test_expand_member_reference_starts_with() {
        let code = "<?php
            class Foo {
                public const STATUS_ACTIVE = 1;
                public const STATUS_INACTIVE = 2;
                public const OTHER = 3;
            }
        ";
        let codebase = create_test_codebase(code);

        let reference =
            TReference::new_member(ascii_lowercase_word(b"foo"), TReferenceMemberSelector::StartsWith(word("STATUS_")));
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_member_reference_ends_with() {
        let code = "<?php
            class Foo {
                public const READ_ERROR = 1;
                public const WRITE_ERROR = 2;
                public const SUCCESS = 0;
            }
        ";
        let codebase = create_test_codebase(code);

        let reference =
            TReference::new_member(ascii_lowercase_word(b"foo"), TReferenceMemberSelector::EndsWith(word("_ERROR")));
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_member_reference_identifier_constant() {
        let code = "<?php
            class Foo {
                public const BAR = 42;
            }
        ";
        let codebase = create_test_codebase(code);

        let reference =
            TReference::new_member(ascii_lowercase_word(b"foo"), TReferenceMemberSelector::Identifier(word("BAR")));
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert_eq!(actual.types.len(), 1);
    }

    #[test]
    fn test_expand_member_reference_identifier_enum_case() {
        let code = "<?php
            enum Status {
                case Active;
            }
        ";
        let codebase = create_test_codebase(code);

        let reference = TReference::new_member(
            ascii_lowercase_word(b"status"),
            TReferenceMemberSelector::Identifier(word("Active")),
        );
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert_eq!(actual.types.len(), 1);
        assert!(matches!(&actual.types[0], TAtomic::Object(TObject::Enum(_))));
    }

    #[test]
    fn test_expand_member_identifier_is_case_sensitive_and_keeps_aliases() {
        let mut codebase =
            create_test_codebase("<?php enum Status { case Active; public const VALUE = 42; public const value = 7; }");
        let metadata = codebase.class_likes.get_mut(&word("status")).unwrap();
        metadata.type_aliases.insert(
            word("VALUE"),
            crate::metadata::ttype::TypeMetadata {
                span: metadata.span,
                type_union: get_string(),
                from_docblock: true,
                inferred: false,
            },
        );

        for (name, expected) in [
            (
                "VALUE",
                TUnion::from_vec(vec![TAtomic::Scalar(TScalar::literal_int(42)), TAtomic::Scalar(TScalar::string())]),
            ),
            ("value", crate::ttype::get_literal_int(7)),
            ("Value", get_mixed()),
            ("Active", TUnion::from_atomic(TAtomic::Object(TObject::new_enum_case(word("Status"), word("Active"))))),
            ("active", get_mixed()),
        ] {
            let mut actual = TUnion::from_atomic(TAtomic::Reference(TReference::new_member(
                word("Status"),
                TReferenceMemberSelector::Identifier(word(name)),
            )));
            expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());
            assert_eq!(actual, expected, "member {name}");
        }
    }

    #[test]
    fn test_expand_member_reference_unknown_class() {
        let codebase = CodebaseMetadata::new();

        let reference = TReference::new_member(word("NonExistent"), TReferenceMemberSelector::Identifier(word("FOO")));
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(|t| matches!(t, TAtomic::Mixed(_))));
    }

    #[test]
    fn test_expand_member_reference_unknown_member() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let reference = TReference::new_member(
            ascii_lowercase_word(b"foo"),
            TReferenceMemberSelector::Identifier(word("NONEXISTENT")),
        );
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(|t| matches!(t, TAtomic::Mixed(_))));
    }

    #[test]
    fn test_expand_member_reference_constant_with_inferred_type() {
        let code = r#"<?php
            class Foo {
                public const VALUE = "hello";
            }
        "#;
        let codebase = create_test_codebase(code);

        let reference =
            TReference::new_member(ascii_lowercase_word(b"foo"), TReferenceMemberSelector::Identifier(word("VALUE")));
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert_eq!(actual.types.len(), 1);
    }

    #[test]
    fn test_expand_member_reference_constant_with_type_metadata() {
        let code = "<?php
            class Foo {
                /** @var int */
                public const VALUE = 42;
            }
        ";
        let codebase = create_test_codebase(code);

        let reference =
            TReference::new_member(ascii_lowercase_word(b"foo"), TReferenceMemberSelector::Identifier(word("VALUE")));
        let input = TUnion::from_atomic(TAtomic::Reference(reference));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert_eq!(actual.types.len(), 1);
    }

    #[test]
    fn test_expand_conditional_both_branches() {
        let code = "<?php class Foo {} class Bar {}";
        let codebase = create_test_codebase(code);

        let conditional = TConditional::new(
            Arc::new(get_mixed()),
            Arc::new(get_string()),
            Arc::new(make_self_object()),
            Arc::new(make_self_object()),
            false,
        );
        let input = TUnion::from_atomic(TAtomic::Conditional(conditional));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t {
                named.name == ascii_lowercase_word(b"foo")
            } else {
                false
            }
        }));
    }

    #[test]
    fn test_expand_conditional_with_self_in_then() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let conditional = TConditional::new(
            Arc::new(get_mixed()),
            Arc::new(get_string()),
            Arc::new(make_self_object()),
            Arc::new(get_int()),
            false,
        );
        let input = TUnion::from_atomic(TAtomic::Conditional(conditional));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_conditional_with_self_in_otherwise() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let conditional = TConditional::new(
            Arc::new(get_mixed()),
            Arc::new(get_string()),
            Arc::new(get_int()),
            Arc::new(make_self_object()),
            false,
        );
        let input = TUnion::from_atomic(TAtomic::Conditional(conditional));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_simple_alias() {
        let code = "<?php
            class Foo {
                /** @phpstan-type MyInt = int */
            }
        ";
        let codebase = create_test_codebase(code);

        let alias = TAlias::new(ascii_lowercase_word(b"foo"), word("MyInt"));
        let input = TUnion::from_atomic(TAtomic::Alias(alias));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_nested_alias() {
        let code = "<?php
            class Foo {
                /** @phpstan-type Inner = int */
                /** @phpstan-type Outer = Inner */
            }
        ";
        let codebase = create_test_codebase(code);

        let alias = TAlias::new(ascii_lowercase_word(b"foo"), word("Outer"));
        let input = TUnion::from_atomic(TAtomic::Alias(alias));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_alias_cycle_detection() {
        let code = "<?php
            /** @phpstan-type SelfRef = int|array<int, SelfRef> */
            class Foo {}
        ";
        let codebase = create_test_codebase(code);

        let alias = TAlias::new(ascii_lowercase_word(b"foo"), word("SelfRef"));
        let input = TUnion::from_atomic(TAtomic::Alias(alias));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_alias_unknown() {
        let codebase = CodebaseMetadata::new();

        let alias = TAlias::new(word("NonExistent"), word("Unknown"));
        let input = TUnion::from_atomic(TAtomic::Alias(alias));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(|t| matches!(t, TAtomic::Alias(_))));
    }

    #[test]
    fn test_expand_alias_direct_self_reference() {
        let code = "<?php
            /** @psalm-type SelfAlias = SelfAlias */
            class Foo {}
        ";
        let codebase = create_test_codebase(code);

        let alias = TAlias::new(ascii_lowercase_word(b"foo"), word("SelfAlias"));
        let input = TUnion::from_atomic(TAtomic::Alias(alias));

        let options = TypeExpansionOptions::default();
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_alias_with_self_inside() {
        let code = "<?php
            class Foo {
                /** @phpstan-type MySelf = self */
            }
        ";
        let codebase = create_test_codebase(code);

        let alias = TAlias::new(ascii_lowercase_word(b"foo"), word("MySelf"));
        let input = TUnion::from_atomic(TAtomic::Alias(alias));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_key_of_array() {
        let codebase = CodebaseMetadata::new();

        let mut keyed = TKeyedArray::new();
        keyed.parameters = Some((Arc::new(get_string()), Arc::new(get_int())));
        let array_type = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));

        let key_of = TKeyOf::new(Arc::new(array_type));
        let input = TUnion::from_atomic(TAtomic::Derived(TDerived::KeyOf(key_of)));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(super::super::atomic::TAtomic::is_string));
    }

    #[test]
    fn test_expand_key_of_with_self() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let mut keyed = TKeyedArray::new();
        keyed.parameters = Some((Arc::new(make_self_object()), Arc::new(get_int())));
        let array_type = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));

        let key_of = TKeyOf::new(Arc::new(array_type));
        let input = TUnion::from_atomic(TAtomic::Derived(TDerived::KeyOf(key_of)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_value_of_array() {
        let codebase = CodebaseMetadata::new();

        let mut keyed = TKeyedArray::new();
        keyed.parameters = Some((Arc::new(get_string()), Arc::new(get_int())));
        let array_type = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));

        let value_of = TValueOf::new(Arc::new(array_type));
        let input = TUnion::from_atomic(TAtomic::Derived(TDerived::ValueOf(value_of)));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(actual.types.iter().any(super::super::atomic::TAtomic::is_int));
    }

    #[test]
    fn test_expand_value_of_enum() {
        let code = "<?php
            enum Status: string {
                case Active = 'active';
                case Inactive = 'inactive';
            }
        ";
        let codebase = create_test_codebase(code);

        let enum_type =
            TUnion::from_atomic(TAtomic::Object(TObject::Enum(TEnum::new(ascii_lowercase_word(b"status")))));

        let value_of = TValueOf::new(Arc::new(enum_type));
        let input = TUnion::from_atomic(TAtomic::Derived(TDerived::ValueOf(value_of)));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_index_access() {
        let codebase = CodebaseMetadata::new();

        use crate::ttype::atomic::array::key::ArrayKey;
        use std::collections::BTreeMap;

        let mut keyed = TKeyedArray::new();
        let mut known_items = BTreeMap::new();
        known_items.insert(ArrayKey::String(word("key")), (false, get_int()));
        keyed.known_items = Some(known_items.into());
        let array_type = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));

        use crate::ttype::get_literal_string;
        let index_type = get_literal_string(word("key"));

        let index_access = TIndexAccess::new(array_type, index_type);
        let input = TUnion::from_atomic(TAtomic::Derived(TDerived::IndexAccess(index_access)));

        let mut actual = input;
        expand_union(&codebase, &mut actual, &TypeExpansionOptions::default());

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_index_access_with_self() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        use crate::ttype::atomic::array::key::ArrayKey;
        use std::collections::BTreeMap;

        let mut keyed = TKeyedArray::new();
        let mut known_items = BTreeMap::new();
        known_items.insert(ArrayKey::String(word("key")), (false, make_self_object()));
        keyed.known_items = Some(known_items.into());
        let array_type = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed)));

        use crate::ttype::get_literal_string;
        let index_type = get_literal_string(word("key"));

        let index_access = TIndexAccess::new(array_type, index_type);
        let input = TUnion::from_atomic(TAtomic::Derived(TDerived::IndexAccess(index_access)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(!actual.types.is_empty());
    }

    #[test]
    fn test_expand_iterable_key_type() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let iterable = TIterable::new(Arc::new(make_self_object()), Arc::new(get_int()));
        let input = TUnion::from_atomic(TAtomic::Iterable(iterable));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Iterable(iter) = &actual.types[0] {
            assert!(iter.get_key_type().types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_iterable_value_type() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let iterable = TIterable::new(Arc::new(get_int()), Arc::new(make_self_object()));
        let input = TUnion::from_atomic(TAtomic::Iterable(iterable));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Iterable(iter) = &actual.types[0] {
            assert!(iter.get_value_type().types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_shared_iterable_leaves_other_owners_unchanged() {
        let codebase = create_test_codebase("<?php class Foo {}");
        let key = Arc::new(get_int());
        let value = Arc::new(make_self_object());
        let mut actual = TUnion::from_atomic(TAtomic::Iterable(TIterable::new(Arc::clone(&key), Arc::clone(&value))));

        expand_union(&codebase, &mut actual, &options_with_self("Foo"));

        let TAtomic::Iterable(iterable) = actual.get_single() else {
            panic!("expected an iterable");
        };
        assert!(Arc::ptr_eq(&iterable.key_type, &key));
        assert!(!Arc::ptr_eq(&iterable.value_type, &value));
        assert_eq!(*value, make_self_object());
        assert_eq!(iterable.value_type.get_id(), word("foo"));
    }

    #[test]
    fn test_get_signature_of_function() {
        let code = r#"<?php
            function myFunc(int $a): string { return ""; }
        "#;
        let codebase = create_test_codebase(code);

        let id = FunctionLikeIdentifier::Function(ascii_lowercase_word(b"myfunc"));

        let sig = get_signature_of_function_like_identifier(&id, &codebase);
        assert!(sig.is_some());

        let sig = sig.unwrap();
        assert_eq!(sig.get_parameters().len(), 1);
        assert!(sig.get_return_type().is_some());
    }

    #[test]
    fn test_get_signature_of_method() {
        let code = "<?php
            class Foo {
                public function bar(string $s): int { return 0; }
            }
        ";
        let codebase = create_test_codebase(code);

        let id = FunctionLikeIdentifier::Method(ascii_lowercase_word(b"foo"), ascii_lowercase_word(b"bar"));

        let sig = get_signature_of_function_like_identifier(&id, &codebase);
        assert!(sig.is_some());

        let sig = sig.unwrap();
        assert_eq!(sig.get_parameters().len(), 1);
    }

    #[test]
    fn test_get_signature_of_closure() {
        let codebase = CodebaseMetadata::new();

        let id = FunctionLikeIdentifier::Closure(word(b"{closure:test.php:1:1}"));
        let sig = get_signature_of_function_like_identifier(&id, &codebase);

        assert!(sig.is_none());
    }

    #[test]
    fn test_get_atomic_of_function() {
        let code = "<?php
            function myFunc(): void {}
        ";
        let codebase = create_test_codebase(code);

        let id = FunctionLikeIdentifier::Function(ascii_lowercase_word(b"myfunc"));

        let atomic = get_atomic_of_function_like_identifier(&id, &codebase);
        assert!(atomic.is_some());
        assert!(matches!(atomic.unwrap(), TAtomic::Callable(TCallable::Signature(_))));
    }

    #[test]
    fn test_get_signature_with_parameters() {
        let code = "<?php
            function multiParam(int $a, string $b, ?float $c = null): bool { return true; }
        ";
        let codebase = create_test_codebase(code);

        let id = FunctionLikeIdentifier::Function(ascii_lowercase_word(b"multiparam"));

        let sig = get_signature_of_function_like_identifier(&id, &codebase);
        assert!(sig.is_some());

        let sig = sig.unwrap();
        assert_eq!(sig.get_parameters().len(), 3);

        let third_param = &sig.get_parameters()[2];
        assert!(third_param.has_default());
    }

    #[test]
    fn test_expand_preserves_by_reference_flag() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let mut input = make_self_object();
        input.flags.insert(UnionFlags::BY_REFERENCE);

        let options = options_with_self("Foo");
        let mut actual = input.clone();
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.flags.contains(UnionFlags::BY_REFERENCE));
    }

    #[test]
    fn test_expand_preserves_possibly_undefined_flag() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let mut input = make_self_object();
        input.flags.insert(UnionFlags::POSSIBLY_UNDEFINED);

        let options = options_with_self("Foo");
        let mut actual = input.clone();
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.flags.contains(UnionFlags::POSSIBLY_UNDEFINED));
    }

    #[test]
    fn test_expand_multiple_self_in_union() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = TUnion::from_vec(vec![
            TAtomic::Object(TObject::Named(TNamedObject::new(word("self")))),
            TAtomic::Object(TObject::Named(TNamedObject::new(word("self")))),
        ]);

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.len() <= 2);
    }

    #[test]
    fn test_expand_deeply_nested_types() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let inner = TList::new(Arc::new(make_self_object()));
        let middle = TList::new(Arc::new(TUnion::from_atomic(TAtomic::Array(TArray::List(inner)))));
        let outer = TList::new(Arc::new(TUnion::from_atomic(TAtomic::Array(TArray::List(middle)))));
        let input = TUnion::from_atomic(TAtomic::Array(TArray::List(outer)));

        let options = options_with_self("Foo");
        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Array(TArray::List(outer)) = &actual.types[0]
            && let TAtomic::Array(TArray::List(middle)) = &outer.element_type.types[0]
            && let TAtomic::Array(TArray::List(inner)) = &middle.element_type.types[0]
        {
            assert!(inner.element_type.types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn test_expand_with_all_options_disabled() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = make_self_object();
        let options = TypeExpansionOptions {
            self_class: None,
            static_class_type: StaticClassType::None,
            function_is_final: false,
            allow_mixin_static_rebind: false,
            preserve_parameter_dependencies: false,
            preserve_template_conditionals: false,
        };

        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        assert!(actual.types.iter().any(|t| {
            if let TAtomic::Object(TObject::Named(named)) = t { named.name == word("self") } else { false }
        }));
    }

    #[test]
    fn test_expand_already_expanded_type() {
        let code = "<?php class Foo {}";
        let codebase = create_test_codebase(code);

        let input = make_named_object("Foo");
        let options = options_with_self("Foo");

        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        let mut actual2 = actual.clone();
        expand_union(&codebase, &mut actual2, &options);

        assert_eq!(actual.types.as_ref(), actual2.types.as_ref());
    }

    #[test]
    fn test_expand_complex_generic_class() {
        let code = "<?php
            /**
             * @template T
             * @template U
             */
            class Container {}
        ";
        let codebase = create_test_codebase(code);

        let named = TNamedObject::new_with_type_parameters(
            ascii_lowercase_word(b"container"),
            Some(vec![make_self_object(), make_static_object()]),
        );
        let input = TUnion::from_atomic(TAtomic::Object(TObject::Named(named)));

        let options = TypeExpansionOptions {
            self_class: Some(ascii_lowercase_word(b"foo")),
            static_class_type: StaticClassType::Name(ascii_lowercase_word(b"bar")),
            ..Default::default()
        };

        let mut actual = input;
        expand_union(&codebase, &mut actual, &options);

        if let TAtomic::Object(TObject::Named(named)) = &actual.types[0]
            && let Some(params) = &named.type_parameters
        {
            assert_eq!(params.len(), 2);
            assert!(params[0].types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"foo")
                } else {
                    false
                }
            }));
            assert!(params[1].types.iter().any(|t| {
                if let TAtomic::Object(TObject::Named(named)) = t {
                    named.name == ascii_lowercase_word(b"bar")
                } else {
                    false
                }
            }));
        }
    }

    #[test]
    fn too_many_mask_combinations_give_their_range() {
        let range = |minimum, maximum| {
            vec![TAtomic::Scalar(TScalar::Integer(TInteger::from_bounds(Some(minimum), Some(maximum))))]
        };

        assert_eq!(mask_combinations(&[1, 2, 4, 8, 16, 32, 64, 128, 256]), range(0, 511));

        let negative = [-1024, -512, 1, 2, 4, 8, 16, 32, 64, 128];
        let all = TIntMask::calculate_mask_combinations(&negative);
        let minimum = all.iter().copied().chain([0]).min().unwrap_or(0);
        let maximum = all.iter().copied().chain([0]).max().unwrap_or(0);
        assert_eq!(mask_combinations(&negative), range(minimum, maximum));
    }
}
