use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use foldhash::HashSet;
use rayon::prelude::*;

use mago_span::Span;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::word;

use crate::assertion::Assertion;
use crate::identifier::method::MethodIdentifier;
use crate::metadata::CodebaseMetadata;
use crate::metadata::class_like::TemplateTypes;
use crate::metadata::flags::MetadataFlags;
use crate::metadata::function_like::FunctionLikeMetadata;
use crate::metadata::parameter::FunctionLikeParameterMetadata;
use crate::metadata::ttype::TypeMetadata;
use crate::misc::GenericParent;
use crate::scanner::merge_return_type_with_native;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::object::TObject;
use crate::ttype::combiner;
use crate::ttype::combiner::CombinerOptions;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator;
use crate::ttype::expander;
use crate::ttype::expander::StaticClassType;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::get_arraykey;
use crate::ttype::get_never;
use crate::ttype::get_void;
use crate::ttype::intersect_union_types;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

fn fits_native(atomic: &TAtomic, native: &TUnion, codebase: &CodebaseMetadata) -> bool {
    let contained = |member: &TUnion| union_comparator::is_contained(codebase, member, native);

    let mut member = TUnion::from_atomic(atomic.clone());

    contained(&member)
        || matches!(atomic, TAtomic::Object(TObject::Named(late_static)) if late_static.is_static
            && native.types.iter().any(|native_atomic| matches!(native_atomic, TAtomic::Object(TObject::Named(native_object))
                if codebase.is_instance_of(native_object.name.as_bytes(), late_static.name.as_bytes()))))
        || {
            expander::expand_union(codebase, &mut member, &TypeExpansionOptions::default());
            contained(&member)
        }
}

/// Keeps the members of an inherited docblock type that fit the child's narrower native type,
/// when some, but not all, of them do.
fn keep_members_fitting_native(native: &TUnion, docblock: &TUnion, codebase: &CodebaseMetadata) -> Option<TUnion> {
    let fitting: Vec<TAtomic> =
        docblock.types.iter().filter(|atomic| fits_native(atomic, native, codebase)).cloned().collect();

    (!fitting.is_empty() && fitting.len() < docblock.types.len()).then(|| TUnion::from_vec(fitting))
}

/// Narrows an inherited `iterable<K, V>` to `array<K, V>` for a child that declares a native `array`.
fn narrow_inherited_iterable_to_array(
    child_native: &TUnion,
    parent_docblock: &TUnion,
    codebase: &CodebaseMetadata,
) -> Option<TUnion> {
    if !child_native.has_array() || !parent_docblock.has_iterable() {
        return None;
    }

    let mut atomics = Vec::with_capacity(parent_docblock.types.len());
    for atomic in parent_docblock.types.iter() {
        if let TAtomic::Iterable(iterable) = atomic {
            let key =
                intersect_union_types(iterable.get_key_type(), &get_arraykey(), codebase).unwrap_or_else(get_arraykey);

            atomics.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                Arc::new(key),
                Arc::new(iterable.get_value_type().clone()),
            ))));
        } else if fits_native(atomic, child_native, codebase) {
            atomics.push(atomic.clone());
        } else {
            return None;
        }
    }

    Some(TUnion::from_vec(atomics))
}

/// Whether the parent's type keeps late static binding that the child's native type drops.
fn drops_late_static(parent: &TUnion, child_native: &TUnion) -> bool {
    let has_late_static = |union: &TUnion| {
        union.types.iter().any(|atomic| matches!(atomic, TAtomic::Object(TObject::Named(named)) if named.is_static))
    };

    has_late_static(parent) && !has_late_static(child_native)
}

fn is_static_return(union: &TUnion) -> bool {
    union.types.iter().all(|atomic| matches!(atomic, TAtomic::Object(TObject::Named(named)) if named.is_static))
}

/// Determines whether to inherit a type from the parent based on variance rules.
///
/// This function implements smart type inheritance that respects intentional variance:
/// - For return types (covariant): Child can narrow the type
/// - For parameters (contravariant): Child can widen the type
///
/// # Arguments
///
/// * `parent_native` - The parent's native (non-docblock) type
/// * `parent_docblock` - The parent's docblock type metadata
/// * `child_native` - The child's native type
/// * `child_docblock` - The child's docblock type metadata
/// * `covariant` - `true` for return types, `false` for parameters
/// * `has_explicit_inheritdoc` - Whether child has explicit @inheritDoc
/// * `codebase` - The codebase for type comparison
///
/// # Returns
/// `true` if the parent's docblock type should be inherited, `false` otherwise
fn should_inherit_docblock_type(
    parent_native: Option<&TUnion>,
    parent_docblock: Option<&TypeMetadata>,
    child_native: Option<&TUnion>,
    child_docblock: Option<&TypeMetadata>,
    covariant: bool,
    has_explicit_inheritdoc: bool,
    codebase: &CodebaseMetadata,
) -> bool {
    // Allow re-inheritance when the existing child type was itself inherited (not user-written).
    // Inherited types are marked `inferred: true`; user-written docblock types are `inferred: false`.
    if child_docblock.is_some_and(|m| !m.inferred) {
        return false;
    }

    if parent_docblock.is_none() && parent_native.is_none() && covariant {
        return false;
    }

    if has_explicit_inheritdoc {
        return true;
    }

    if parent_docblock.is_none() {
        return false;
    }

    let Some(child_native) = child_native else {
        return true;
    };

    let Some(parent_native) = parent_native else {
        let Some(parent_docblock) = parent_docblock else {
            return false;
        };

        let mut flattened_type;
        let mut parent_docblock_type = &parent_docblock.type_union;
        if parent_docblock_type.types.iter().any(TAtomic::is_conditional) {
            flattened_type = parent_docblock_type.clone();
            expander::expand_union(codebase, &mut flattened_type, &expander::TypeExpansionOptions::default());
            parent_docblock_type = &flattened_type;
        }

        if covariant {
            let child_contained_in_parent_docblock =
                union_comparator::is_contained(codebase, child_native, parent_docblock_type);

            if child_contained_in_parent_docblock && !drops_late_static(parent_docblock_type, child_native) {
                return false;
            }

            let docblock_type = if !child_native.accepts_null() && parent_docblock_type.has_null() {
                Cow::Owned(parent_docblock_type.to_non_nullable())
            } else {
                Cow::Borrowed(parent_docblock_type)
            };

            return union_comparator::is_contained(codebase, &docblock_type, child_native)
                || docblock_type.types.iter().all(|atomic| fits_native(atomic, child_native, codebase))
                || narrow_inherited_iterable_to_array(child_native, &docblock_type, codebase).is_some()
                || keep_members_fitting_native(child_native, &docblock_type, codebase).is_some();
        }

        let parent_docblock_contained_in_child =
            union_comparator::is_contained(codebase, parent_docblock_type, child_native);

        return parent_docblock_contained_in_child;
    };

    if covariant {
        let child_contained_in_parent = union_comparator::is_contained(codebase, child_native, parent_native);

        let types_equal = (is_static_return(child_native) && is_static_return(parent_native))
            || child_contained_in_parent && union_comparator::is_contained(codebase, parent_native, child_native);

        if types_equal {
            return true;
        }

        if let Some(parent_docblock) = parent_docblock {
            let child_contained_in_parent_docblock =
                union_comparator::is_contained(codebase, child_native, &parent_docblock.type_union);

            if child_contained_in_parent_docblock && !drops_late_static(&parent_docblock.type_union, child_native) {
                return false;
            }

            let docblock_type = if !child_native.accepts_null() && parent_docblock.type_union.has_null() {
                Cow::Owned(parent_docblock.type_union.to_non_nullable())
            } else {
                Cow::Borrowed(&parent_docblock.type_union)
            };

            let docblock_compatible_with_child = union_comparator::is_contained(codebase, &docblock_type, child_native);

            return docblock_compatible_with_child
                || docblock_type.types.iter().all(|atomic| fits_native(atomic, child_native, codebase))
                || narrow_inherited_iterable_to_array(child_native, &docblock_type, codebase).is_some()
                || keep_members_fitting_native(child_native, &docblock_type, codebase).is_some();
        }

        false
    } else {
        let parent_contained_in_child = union_comparator::is_contained(codebase, parent_native, child_native);

        let types_equal =
            parent_contained_in_child && union_comparator::is_contained(codebase, child_native, parent_native);

        types_equal || !parent_contained_in_child
    }
}

/// Performs docblock inheritance for methods that need it.
///
/// Methods inherit docblock from their parent class/interface/trait if:
/// 1. They have an explicit `@inheritDoc` tag, OR
/// 2. They have NO docblock at all (implicit inheritance)
///
/// Template parameters (e.g., `T`) are substituted with concrete types
/// (e.g., `string` when class implements `Interface<string>`).
///
/// When `safe_symbols` is non-empty, classes where both the child and parent
/// are safe are skipped — their docblock inheritance is unchanged from the
/// previous run.
///
/// When `dirty_classes` is provided, only those classes (and their descendants)
/// are considered — O(dirty + descendants) instead of O(all classes).
pub fn inherit_method_docblocks(
    codebase: &mut CodebaseMetadata,
    safe_symbols: &mago_word::WordSet,
    dirty_classes: Option<&WordSet>,
    parallel: bool,
) {
    let thrown_contracts =
        collect_method_work(codebase, safe_symbols, dirty_classes, parallel, collect_merged_thrown_contracts);
    for (class_name, member_name, hook_name, thrown_type) in thrown_contracts {
        let thrown_types = if let Some(hook_name) = hook_name {
            codebase
                .class_likes
                .get_mut(&class_name)
                .and_then(|class| class.properties.get_mut(&member_name))
                .and_then(|property| property.hooks.get_mut(&hook_name))
                .map(|hook| &mut hook.thrown_types)
        } else {
            codebase.function_likes.get_mut(&(class_name, member_name)).map(|method| &mut method.thrown_types)
        };

        if let Some(thrown_types) = thrown_types {
            *thrown_types = vec![thrown_type];
        }
    }

    let inheritance_work =
        collect_method_work(codebase, safe_symbols, dirty_classes, parallel, collect_inheritance_work);

    apply_inheritance_work(codebase, inheritance_work, parallel);
}

fn collect_method_work<T>(
    codebase: &CodebaseMetadata,
    safe_symbols: &WordSet,
    dirty_classes: Option<&WordSet>,
    parallel: bool,
    collect: impl Fn(Word, &crate::metadata::class_like::ClassLikeMetadata, &CodebaseMetadata, &mut Vec<T>) + Sync,
) -> Vec<T>
where
    T: Send,
{
    let mut work = Vec::new();

    // When dirty_classes is provided, expand to include descendants,
    // then use targeted lookups instead of iterating all class_likes.
    if let Some(dirty) = dirty_classes {
        let mut targets = dirty.clone();
        for class_name in dirty {
            if let Some(descendants) = codebase.all_class_like_descendants.get(class_name) {
                targets.extend(descendants.iter().copied());
            }
        }

        for class_name in &targets {
            if !safe_symbols.is_empty() && safe_symbols.contains(class_name) {
                continue;
            }
            if let Some(class_metadata) = codebase.class_likes.get(class_name) {
                collect(*class_name, class_metadata, codebase, &mut work);
            }
        }
    } else if parallel && codebase.class_likes.len() >= 1024 && rayon::current_num_threads() > 1 {
        work = collect_parallel_inheritance_work(codebase, safe_symbols, |name, metadata, work| {
            collect(name, metadata, codebase, work);
        });
    } else {
        for (class_name, class_metadata) in &codebase.class_likes {
            if !safe_symbols.is_empty() && safe_symbols.contains(class_name) {
                continue;
            }
            collect(*class_name, class_metadata, codebase, &mut work);
        }
    }

    work
}

fn collect_merged_thrown_contracts(
    class_name: Word,
    class_metadata: &crate::metadata::class_like::ClassLikeMetadata,
    codebase: &CodebaseMetadata,
    work: &mut Vec<(Word, Word, Option<Word>, TypeMetadata)>,
) {
    for (method_name, method_ids) in &class_metadata.overridden_method_ids {
        if method_ids.len() < 2
            || codebase
                .function_likes
                .get(&(class_name, *method_name))
                .is_none_or(|method| has_own_thrown_types(&method.thrown_types))
        {
            continue;
        }

        let inherited = method_ids.iter().filter(|(parent, _)| **parent != class_name).filter_map(|(parent, id)| {
            let method = codebase.function_likes.get(&(id.get_class_name(), id.get_method_name()))?;

            Some((*parent, method.thrown_types.as_slice()))
        });

        if let Some(merged) = merge_thrown_contracts(codebase, class_metadata, inherited) {
            work.push((class_name, *method_name, None, merged));
        }
    }

    for (property_name, parents) in &class_metadata.overridden_property_ids {
        if parents.len() < 2 {
            continue;
        }

        let Some(property) = class_metadata.properties.get(property_name) else {
            continue;
        };

        for (hook_name, hook) in &property.hooks {
            if has_own_thrown_types(&hook.thrown_types) {
                continue;
            }

            let inherited = parents.iter().filter(|parent| **parent != class_name).filter_map(|parent| {
                let hook = codebase.class_likes.get(parent)?.properties.get(property_name)?.hooks.get(hook_name)?;

                Some((*parent, hook.thrown_types.as_slice()))
            });

            if let Some(merged) = merge_thrown_contracts(codebase, class_metadata, inherited) {
                work.push((class_name, *property_name, Some(*hook_name), merged));
            }
        }
    }
}

fn has_own_thrown_types(thrown_types: &[TypeMetadata]) -> bool {
    thrown_types.iter().any(|thrown_type| !thrown_type.inferred)
}

fn merge_thrown_contracts<'meta>(
    codebase: &CodebaseMetadata,
    class_metadata: &crate::metadata::class_like::ClassLikeMetadata,
    inherited: impl Iterator<Item = (Word, &'meta [TypeMetadata])>,
) -> Option<TypeMetadata> {
    let documented: Vec<_> = inherited.filter(|(_, thrown_types)| has_own_thrown_types(thrown_types)).collect();
    if documented.len() < 2 {
        return None;
    }

    let contracts: Option<Vec<TypeMetadata>> = documented
        .iter()
        .filter(|(parent, _)| {
            !documented
                .iter()
                .any(|(other, _)| other != parent && codebase.is_instance_of(other.as_bytes(), parent.as_bytes()))
        })
        .map(|(parent, thrown_types)| merge_own_thrown_types(codebase, class_metadata, *parent, thrown_types))
        .collect();

    let mut merged =
        contracts.filter(|contracts| contracts.len() > 1)?.into_iter().reduce(|mut merged, contract| {
            merged.type_union =
                intersect_union_types(&merged.type_union, &contract.type_union, codebase).unwrap_or_else(get_never);
            merged
        })?;

    if merged.type_union.is_never() {
        merged.type_union = get_void();
    }

    Some(merged)
}

fn merge_own_thrown_types(
    codebase: &CodebaseMetadata,
    class_metadata: &crate::metadata::class_like::ClassLikeMetadata,
    parent: Word,
    thrown_types: &[TypeMetadata],
) -> Option<TypeMetadata> {
    let template_result = class_template_result(class_metadata, parent);
    let mut span = None;
    let mut atomics = Vec::new();
    for thrown_type in thrown_types.iter().filter(|thrown_type| !thrown_type.inferred) {
        span.get_or_insert(thrown_type.span);

        let mut type_union = localize(&thrown_type.type_union, template_result.as_ref(), codebase).into_owned();
        if type_union.has_template_types() {
            return None;
        }

        if type_union.is_expandable() {
            expander::expand_union(
                codebase,
                &mut type_union,
                &TypeExpansionOptions {
                    self_class: Some(parent),
                    static_class_type: StaticClassType::Name(class_metadata.name),
                    ..TypeExpansionOptions::default()
                },
            );
        }

        atomics.extend(type_union.types.into_owned().into_iter().filter(|atomic| !atomic.is_void()));
    }

    let type_union = if atomics.is_empty() {
        get_never()
    } else {
        TUnion::from_vec(combiner::combine(atomics, codebase, CombinerOptions::default()))
    };

    Some(TypeMetadata { type_union, span: span?, from_docblock: true, inferred: true })
}

fn collect_parallel_inheritance_work<T>(
    codebase: &CodebaseMetadata,
    safe_symbols: &WordSet,
    collect: impl Fn(Word, &crate::metadata::class_like::ClassLikeMetadata, &mut Vec<T>) + Sync,
) -> Vec<T>
where
    T: Send,
{
    let classes: Vec<_> = codebase.class_likes.iter().filter(|(name, _)| !safe_symbols.contains(*name)).collect();
    let chunk_size = classes.len().div_ceil(rayon::current_num_threads() * 4).max(128);
    let chunks: Vec<Vec<T>> = classes
        .par_chunks(chunk_size)
        .map(|chunk| {
            let mut work = Vec::new();
            for (name, metadata) in chunk {
                collect(**name, metadata, &mut work);
            }
            work
        })
        .collect();

    // Keep class and member order so equal-depth entries retain their serial order.
    let mut work = Vec::with_capacity(chunks.iter().map(Vec::len).sum());
    for chunk in chunks {
        work.extend(chunk);
    }
    work
}

/// Collects inheritance work items for a single class.
fn collect_inheritance_work(
    class_name: Word,
    class_metadata: &crate::metadata::class_like::ClassLikeMetadata,
    codebase: &CodebaseMetadata,
    inheritance_work: &mut Vec<(usize, Word, Word, Word, Word)>,
) {
    let depth = class_metadata.all_parent_classes.len() + class_metadata.all_parent_interfaces.len();
    let constructor_name = word("__construct");
    for (method_name, method_ids) in &class_metadata.overridden_method_ids {
        if !codebase.function_likes.contains_key(&(class_name, *method_name)) {
            continue;
        }

        if *method_name == constructor_name
            && !method_ids.keys().any(|parent| {
                codebase.class_likes.get(parent).is_some_and(|parent| parent.flags.has_consistent_constructor())
            })
        {
            continue;
        }

        let is_magic_candidate = |candidate: &Word| {
            codebase
                .function_likes
                .get(&(*candidate, *method_name))
                .is_some_and(|parent_method| parent_method.flags.is_magic_method())
        };

        let mut candidates: Vec<Word> = Vec::new();

        let mut visited = vec![class_metadata.name];
        let mut current_class = class_metadata.direct_parent_class;
        while let Some(parent_name) = current_class {
            if visited.contains(&parent_name) {
                break;
            }

            visited.push(parent_name);
            if method_ids.contains_key(&parent_name) {
                candidates.push(parent_name);
            }
            current_class = codebase.class_likes.get(&parent_name).and_then(|m| m.direct_parent_class);
        }

        let mut interfaces: Vec<Word> = class_metadata
            .all_parent_interfaces
            .iter()
            .filter(|interface| method_ids.contains_key(*interface))
            .copied()
            .collect();
        if interfaces.len() > 1 {
            // Prefer a redeclaration on a derived interface over its ancestors.
            // Alphabetical order alone can select an ancestor's broader PHPDoc.
            interfaces.sort_unstable_by_key(|interface| {
                let depth =
                    codebase.class_likes.get(interface).map_or(0, |metadata| metadata.all_parent_interfaces.len());
                (std::cmp::Reverse(depth), *interface)
            });
        }
        if let Some(first) = candidates.first().or_else(|| interfaces.first()).copied()
            && let Some(first_method) = codebase.function_likes.get(&(first, *method_name))
            && has_docblock_types(first_method)
            && interfaces.iter().any(|other| {
                *other != first
                    && !codebase.is_instance_of(first.as_bytes(), other.as_bytes())
                    && codebase.function_likes.get(&(*other, *method_name)).is_some_and(|other_method| {
                        has_docblock_types(other_method)
                            && !documents_same_signature(
                                codebase,
                                class_metadata,
                                (first, first_method),
                                (*other, other_method),
                            )
                    })
            })
        {
            continue;
        }

        candidates.extend(interfaces);

        candidates.extend(
            class_metadata.used_traits.iter().filter(|trait_name| method_ids.contains_key(*trait_name)).copied(),
        );

        let pick = |is_magic: bool| candidates.iter().find(|candidate| is_magic_candidate(candidate) == is_magic);

        let parent_method_id: Option<(Word, Word)> = pick(false)
            .or_else(|| pick(true))
            .map(|parent| (*parent, *method_name))
            .or_else(|| method_ids.first().map(|(_, method_id)| (method_id.get_class_name(), *method_name)));

        if let Some((parent_class, parent_method)) = parent_method_id {
            inheritance_work.push((depth, class_name, *method_name, parent_class, parent_method));
        }
    }
}

fn docblock_fits_native(docblock: Option<&TypeMetadata>, native: Option<&TUnion>, codebase: &CodebaseMetadata) -> bool {
    let (Some(docblock), Some(native)) = (docblock, native) else {
        return true;
    };

    docblock.type_union.has_template_types()
        || docblock.type_union.is_expandable()
        || union_comparator::is_contained(codebase, &docblock.type_union, native)
}

fn own_type<'meta>(
    effective: Option<&'meta TypeMetadata>,
    native: Option<&'meta TypeMetadata>,
) -> Option<&'meta TypeMetadata> {
    effective.filter(|metadata| !metadata.inferred).or(native)
}

fn own_return_type(method: &FunctionLikeMetadata) -> Option<&TypeMetadata> {
    own_type(method.return_type_metadata.as_ref(), method.return_type_declaration_metadata.as_ref())
}

fn own_parameter_type(parameter: &FunctionLikeParameterMetadata) -> Option<&TypeMetadata> {
    own_type(parameter.get_type_metadata(), parameter.get_type_declaration_metadata())
}

fn has_docblock_types(method: &FunctionLikeMetadata) -> bool {
    std::iter::once(own_return_type(method))
        .chain(method.parameters.iter().map(own_parameter_type))
        .flatten()
        .any(|metadata| metadata.from_docblock)
}

fn class_template_result(
    class_metadata: &crate::metadata::class_like::ClassLikeMetadata,
    owner: Word,
) -> Option<TemplateResult> {
    let parameters = class_metadata.template_extended_parameters.get(&owner).filter(|types| !types.is_empty())?;
    let mut result = TemplateResult::default();
    for (name, concrete_type) in parameters {
        result.add_lower_bound(*name, GenericParent::ClassLike(owner), concrete_type.clone());
    }

    Some(result)
}

fn documents_same_signature(
    codebase: &CodebaseMetadata,
    class_metadata: &crate::metadata::class_like::ClassLikeMetadata,
    (first_class, first): (Word, &FunctionLikeMetadata),
    (second_class, second): (Word, &FunctionLikeMetadata),
) -> bool {
    let expand = |mut union: TUnion| {
        let static_class_type = StaticClassType::Name(class_metadata.name);
        expander::expand_union(
            codebase,
            &mut union,
            &TypeExpansionOptions { static_class_type, ..TypeExpansionOptions::default() },
        );

        union
    };

    let first_result = class_template_result(class_metadata, first_class);
    let second_result = class_template_result(class_metadata, second_class);
    let same = |first_type: Option<&TypeMetadata>, second_type: Option<&TypeMetadata>| match (first_type, second_type) {
        (Some(first_type), Some(second_type)) => {
            let first_type = localize(&first_type.type_union, first_result.as_ref(), codebase);
            let second_type = localize(&second_type.type_union, second_result.as_ref(), codebase);

            first_type == second_type || expand(first_type.into_owned()) == expand(second_type.into_owned())
        }
        (first_type, second_type) => first_type.is_none() && second_type.is_none(),
    };

    first.parameters.len() == second.parameters.len()
        && first.parameters.iter().zip(&second.parameters).all(|(first_parameter, second_parameter)| {
            same(own_parameter_type(first_parameter), own_parameter_type(second_parameter))
        })
        && same(own_return_type(first), own_return_type(second))
}

fn localize<'union>(
    union: &'union TUnion,
    result: Option<&TemplateResult>,
    codebase: &CodebaseMetadata,
) -> Cow<'union, TUnion> {
    match result {
        Some(result) => Cow::Owned(inferred_type_replacer::replace(union, result, codebase)),
        None => Cow::Borrowed(union),
    }
}

struct MethodInheritance {
    child_method_id: (Word, Word),
    return_type: Option<TypeMetadata>,
    params_to_inherit: Vec<bool>,
    param_types: Vec<Option<(TUnion, Span, bool)>>,
    param_out_types: Vec<(Option<TypeMetadata>, bool)>,
    template_types: Option<TemplateTypes>,
    thrown_types: Option<Vec<TypeMetadata>>,
    clear_inferred_assertions: bool,
    assertions: Option<BTreeMap<Word, Vec<Assertion>>>,
    if_true_assertions: Option<BTreeMap<Word, Vec<Assertion>>>,
    if_false_assertions: Option<BTreeMap<Word, Vec<Assertion>>>,
    extra_parameters: Vec<FunctionLikeParameterMetadata>,
}

/// Sorts and applies docblock inheritance work items.
fn apply_inheritance_work(
    codebase: &mut CodebaseMetadata,
    mut inheritance_work: Vec<(usize, Word, Word, Word, Word)>,
    parallel: bool,
) {
    inheritance_work.sort_by_key(|work| work.0);

    if !parallel || inheritance_work.len() < 1024 || rayon::current_num_threads() == 1 {
        for work in inheritance_work {
            if let Some(inheritance) = resolve_method_inheritance(codebase, work) {
                apply_method_inheritance(codebase, inheritance);
            }
        }

        return;
    }

    let mut written: HashSet<(Word, Word)> = HashSet::default();
    let mut start = 0;
    for (index, &(_, class_name, method_name, parent_class, parent_method)) in inheritance_work.iter().enumerate() {
        if written.contains(&(parent_class, parent_method)) || !written.insert((class_name, method_name)) {
            apply_inheritance_run(codebase, &inheritance_work[start..index]);
            written.clear();
            written.insert((class_name, method_name));
            start = index;
        }
    }

    apply_inheritance_run(codebase, &inheritance_work[start..]);
}

/// Resolves a run of items, none reading a method written earlier in the run, against the state
/// before the run; items whose type comparisons may read other method signatures resolve in order.
fn apply_inheritance_run(codebase: &mut CodebaseMetadata, run: &[(usize, Word, Word, Word, Word)]) {
    let resolved: Vec<Option<Option<MethodInheritance>>> = run
        .par_iter()
        .with_min_len(32)
        .map_init(SignatureReads::default, |reads, work| {
            (!reads.of_item(codebase, *work)).then(|| resolve_method_inheritance(codebase, *work))
        })
        .collect();

    for (work, resolved) in run.iter().zip(resolved) {
        let inheritance = match resolved {
            Some(inheritance) => inheritance,
            None => resolve_method_inheritance(codebase, *work),
        };

        if let Some(inheritance) = inheritance {
            apply_method_inheritance(codebase, inheritance);
        }
    }
}

/// Finds items whose type comparisons may read method signatures: those of traversable and
/// invokable objects, of callable aliases, and of members reached by expanding a type.
#[derive(Default)]
struct SignatureReads<'types> {
    classes: WordMap<bool>,
    nodes: Vec<TypeRef<'types>>,
}

impl<'types> SignatureReads<'types> {
    fn of_item(
        &mut self,
        codebase: &'types CodebaseMetadata,
        (_, class_name, method_name, parent_class, parent_method): (usize, Word, Word, Word, Word),
    ) -> bool {
        let (Some(parent), Some(child), Some(child_class)) = (
            codebase.function_likes.get(&(parent_class, parent_method)),
            codebase.function_likes.get(&(class_name, method_name)),
            codebase.class_likes.get(&class_name),
        ) else {
            return false;
        };

        self.of_signature(codebase, parent)
            || self.of_signature(codebase, child)
            || parent.thrown_types.iter().any(|thrown| self.of_union(codebase, &thrown.type_union))
            || [&parent.assertions, &parent.if_true_assertions, &parent.if_false_assertions]
                .into_iter()
                .flat_map(BTreeMap::values)
                .flatten()
                .any(|assertion| match assertion {
                    Assertion::InArray(union) | Assertion::NotInArray(union) => self.of_union(codebase, union),
                    _ => assertion.get_type().is_some_and(|atomic| self.of_nodes(codebase, TypeRef::Atomic(atomic))),
                })
            || child_class
                .template_extended_parameters
                .get(&parent_class)
                .is_some_and(|parameters| parameters.values().any(|union| self.of_union(codebase, union)))
    }

    fn of_signature(&mut self, codebase: &'types CodebaseMetadata, method: &'types FunctionLikeMetadata) -> bool {
        method
            .return_type_metadata
            .iter()
            .chain(&method.return_type_declaration_metadata)
            .chain(
                method
                    .parameters
                    .iter()
                    .flat_map(|parameter| parameter.type_metadata.iter().chain(&parameter.type_declaration_metadata)),
            )
            .any(|metadata| self.of_union(codebase, &metadata.type_union))
    }

    fn of_union(&mut self, codebase: &'types CodebaseMetadata, union: &'types TUnion) -> bool {
        self.of_nodes(codebase, TypeRef::Union(union))
    }

    fn of_nodes(&mut self, codebase: &'types CodebaseMetadata, root: TypeRef<'types>) -> bool {
        self.nodes.clear();
        self.nodes.push(root);
        while let Some(node) = self.nodes.pop() {
            match node {
                TypeRef::Union(union) => union.append_child_nodes(&mut self.nodes),
                TypeRef::Atomic(atomic) => {
                    if self.of_atomic(codebase, atomic) {
                        return true;
                    }

                    atomic.append_child_nodes(&mut self.nodes);
                }
            }
        }

        false
    }

    fn of_atomic(&mut self, codebase: &CodebaseMetadata, atomic: &TAtomic) -> bool {
        match atomic {
            TAtomic::Object(object) => object.get_name().is_some_and(|name| {
                *self.classes.entry(name).or_insert_with(|| {
                    let traversable = word("traversable");
                    let invoke =
                        codebase.get_declaring_method_identifier(&MethodIdentifier::new(name, word("__invoke")));

                    codebase.get_class_like(name.as_bytes()).is_some_and(|class| {
                        class.name == traversable || class.all_parent_interfaces.contains(&traversable)
                    }) || codebase
                        .method_exists(invoke.get_class_name().as_bytes(), invoke.get_method_name().as_bytes())
                })
            }),
            TAtomic::Callable(TCallable::Alias(_))
            | TAtomic::Reference(_)
            | TAtomic::Alias(_)
            | TAtomic::Derived(_)
            | TAtomic::Conditional(_) => true,
            _ => false,
        }
    }
}

fn resolve_method_inheritance(
    codebase: &CodebaseMetadata,
    (_, class_name, method_name, parent_class, parent_method): (usize, Word, Word, Word, Word),
) -> Option<MethodInheritance> {
    let child_method_id = (class_name, method_name);
    let parent_method_id = (parent_class, parent_method);

    let parent_method = codebase.function_likes.get(&parent_method_id)?;

    if parent_method.flags.is_magic_method() {
        return None;
    }

    let parent_return_type = parent_method.return_type_metadata.as_ref();
    let parent_native_return_type = parent_method.return_type_declaration_metadata.as_ref();
    let parent_parameters = &parent_method.parameters;
    let parent_template_types = &parent_method.template_types;
    let parent_thrown_types = &parent_method.thrown_types;
    // Assertions mago inferred from the parent's body describe that body, not an override's.
    let no_assertions = BTreeMap::new();
    let (parent_assertions, parent_if_true_assertions, parent_if_false_assertions) =
        if parent_method.assertions_inferred {
            (&no_assertions, &no_assertions, &no_assertions)
        } else {
            (&parent_method.assertions, &parent_method.if_true_assertions, &parent_method.if_false_assertions)
        };

    let child_class = codebase.class_likes.get(&class_name)?;

    let parent_template_params = child_class.template_extended_parameters.get(&parent_class);
    let mut template_result = parent_template_params.filter(|parameters| !parameters.is_empty()).map(|parent_params| {
        let mut template_result = TemplateResult::default();
        for (template_name, concrete_type) in parent_params {
            template_result.add_lower_bound(
                *template_name,
                GenericParent::ClassLike(parent_class),
                concrete_type.clone(),
            );
        }
        template_result
    });

    if let Some(child_method) = codebase.function_likes.get(&child_method_id) {
        for (template_name, parent_template) in parent_template_types {
            let Some(child_template) = child_method.template_types.get(template_name) else {
                continue;
            };

            template_result.get_or_insert_with(TemplateResult::default).add_lower_bound(
                *template_name,
                parent_template.defining_entity,
                TUnion::from_atomic(TAtomic::GenericParameter(TGenericParameter::new(
                    *template_name,
                    Arc::new(child_template.constraint.clone()),
                    child_template.defining_entity,
                ))),
            );
        }
    }

    let substitute_type = |metadata: &TypeMetadata| {
        if let Some(template_result) = template_result.as_ref() {
            inferred_type_replacer::replace(&metadata.type_union, template_result, codebase)
        } else {
            metadata.type_union.clone()
        }
    };

    let parent_return_type = parent_return_type.map(|metadata| {
        if template_result.is_some() {
            Cow::Owned(TypeMetadata {
                type_union: substitute_type(metadata),
                span: metadata.span,
                from_docblock: metadata.from_docblock,
                inferred: metadata.inferred,
            })
        } else {
            Cow::Borrowed(metadata)
        }
    });

    let (
        should_inherit_return,
        params_to_inherit,
        should_inherit_templates,
        should_inherit_thrown,
        should_inherit_assertions,
        should_inherit_if_true_assertions,
        should_inherit_if_false_assertions,
        should_clear_inferred_assertions,
    ) = {
        let child_method = codebase.function_likes.get(&child_method_id)?;

        let has_explicit_inherit_doc = child_method.flags.contains(MetadataFlags::INHERITS_DOCS);

        let should_inherit_return = should_inherit_docblock_type(
            parent_native_return_type.map(|m| &m.type_union),
            parent_return_type.as_deref().filter(|m| m.from_docblock),
            child_method.return_type_declaration_metadata.as_ref().map(|m| &m.type_union),
            child_method.return_type_metadata.as_ref().filter(|m| m.from_docblock),
            true,
            has_explicit_inherit_doc,
            codebase,
        );

        let params_to_inherit: Vec<bool> = parent_parameters
            .iter()
            .enumerate()
            .map(|(i, parent_param)| {
                let Some(child_param) = child_method.parameters.get(i) else {
                    return false;
                };

                // A variadic parameter takes the place of every parent parameter from here on, not only this one.
                if child_param.flags.is_variadic() && !parent_param.flags.is_variadic() {
                    return false;
                }

                let parent_docblock = parent_param.type_metadata.as_ref().filter(|m| m.from_docblock);
                let child_native = child_param.type_declaration_metadata.as_ref().map(|m| &m.type_union);

                should_inherit_docblock_type(
                    parent_param.type_declaration_metadata.as_ref().map(|m| &m.type_union),
                    parent_docblock,
                    child_native,
                    child_param.type_metadata.as_ref().filter(|m| m.from_docblock),
                    false,
                    has_explicit_inherit_doc,
                    codebase,
                ) && docblock_fits_native(parent_docblock, child_native, codebase)
            })
            .collect();

        let should_inherit_templates = child_method.template_types.is_empty() && !parent_template_types.is_empty();
        let should_inherit_thrown = child_method.thrown_types.is_empty() && !parent_thrown_types.is_empty();

        let parent_has_any_assertions = !parent_assertions.is_empty()
            || !parent_if_true_assertions.is_empty()
            || !parent_if_false_assertions.is_empty();
        let child_assertions_are_inferred = child_method.assertions_inferred;

        let child_assertions_overridable =
            |child: &BTreeMap<Word, Vec<Assertion>>| -> bool { child.is_empty() || child_assertions_are_inferred };

        let should_inherit_assertions =
            child_assertions_overridable(&child_method.assertions) && !parent_assertions.is_empty();
        let should_inherit_if_true_assertions =
            child_assertions_overridable(&child_method.if_true_assertions) && !parent_if_true_assertions.is_empty();
        let should_inherit_if_false_assertions =
            child_assertions_overridable(&child_method.if_false_assertions) && !parent_if_false_assertions.is_empty();

        let should_clear_inferred_assertions = parent_has_any_assertions && child_assertions_are_inferred;

        (
            should_inherit_return,
            params_to_inherit,
            should_inherit_templates,
            should_inherit_thrown,
            should_inherit_assertions,
            should_inherit_if_true_assertions,
            should_inherit_if_false_assertions,
            should_clear_inferred_assertions,
        )
    };

    // An `@method` tag that lists fewer parameters than the real method it overrides keeps the rest of them.
    let extra_parameters = codebase
        .function_likes
        .get(&child_method_id)
        .filter(|child_method| child_method.flags.is_magic_method())
        .and_then(|child_method| parent_parameters.get(child_method.parameters.len()..))
        .map(<[FunctionLikeParameterMetadata]>::to_vec)
        .unwrap_or_default();

    if extra_parameters.is_empty()
        && !should_inherit_return
        && !params_to_inherit.iter().any(|inherit| *inherit)
        && !parent_parameters.iter().any(|parameter| parameter.out_type.is_some())
        && !should_inherit_templates
        && !should_inherit_thrown
        && !should_inherit_assertions
        && !should_inherit_if_true_assertions
        && !should_inherit_if_false_assertions
        && !should_clear_inferred_assertions
    {
        return None;
    }

    let renamed_parameters: Vec<(Word, Word)> = codebase
        .function_likes
        .get(&child_method_id)
        .map(|child_method| {
            parent_parameters
                .iter()
                .zip(&child_method.parameters)
                .map(|(parent, child)| (parent.get_name().0, child.get_name().0))
                .filter(|(parent, child)| parent != child)
                .collect()
        })
        .unwrap_or_default();

    let substituted_return_type = parent_return_type.filter(|_| should_inherit_return).map(|metadata| {
        let metadata = metadata.into_owned();
        let type_union = if renamed_parameters.is_empty() {
            metadata.type_union
        } else {
            rename_conditional_parameters(&metadata.type_union, &renamed_parameters)
        };

        (type_union, metadata.span, metadata.from_docblock)
    });

    let substituted_param_types: Vec<Option<(TUnion, Span, bool)>> = parent_parameters
        .iter()
        .zip(&params_to_inherit)
        .map(|(parameter, inherit)| {
            parameter
                .type_metadata
                .as_ref()
                .filter(|_| *inherit)
                .map(|metadata| (substitute_type(metadata), metadata.span, metadata.from_docblock))
        })
        .collect();

    let substituted_param_out_types: Vec<(Option<TypeMetadata>, bool)> = parent_parameters
        .iter()
        .map(|parameter| {
            let out_type = parameter.out_type.as_ref().map(|metadata| TypeMetadata {
                type_union: substitute_type(metadata),
                span: metadata.span,
                from_docblock: true,
                inferred: true,
            });

            (out_type, parameter.flags.is_variadic())
        })
        .collect();

    let parent_templates_to_apply = if should_inherit_templates { Some(parent_template_types.clone()) } else { None };
    let parent_thrown_to_apply = should_inherit_thrown.then(|| {
        parent_thrown_types
            .iter()
            .map(|metadata| TypeMetadata {
                type_union: substitute_type(metadata),
                span: metadata.span,
                from_docblock: true,
                inferred: true,
            })
            .collect()
    });

    let resolve_assertions = |assertions: &BTreeMap<Word, Vec<Assertion>>| {
        assertions
            .iter()
            .map(|(name, assertions)| {
                let resolved = if let Some(template_result) = template_result.as_ref() {
                    assertions.iter().flat_map(|a| a.resolve_templates(codebase, template_result)).collect()
                } else {
                    assertions.clone()
                };

                (*name, resolved)
            })
            .collect()
    };

    let parent_assertions_to_apply =
        if should_inherit_assertions { Some(resolve_assertions(parent_assertions)) } else { None };
    let parent_if_true_assertions_to_apply =
        if should_inherit_if_true_assertions { Some(resolve_assertions(parent_if_true_assertions)) } else { None };
    let parent_if_false_assertions_to_apply =
        if should_inherit_if_false_assertions { Some(resolve_assertions(parent_if_false_assertions)) } else { None };

    let narrowed_return =
        if should_inherit_return && let Some((type_union, span, from_docblock)) = substituted_return_type {
            let child_method = codebase.function_likes.get(&child_method_id);
            let child_native_return = child_method.and_then(|m| m.return_type_declaration_metadata.as_ref());
            let child_native_return_is_user_defined = child_method.is_some_and(|m| m.flags.is_user_defined());

            let narrowed_type = if let Some(child_native_return) = child_native_return {
                let child_is_more_specific = union_comparator::is_return_type_contained_by(
                    codebase,
                    &child_native_return.type_union,
                    &type_union,
                    false,
                    &mut ComparisonResult::new(),
                );

                let child_matches_parent_native = parent_native_return_type.is_some_and(|parent_native_return| {
                    (is_static_return(&child_native_return.type_union)
                        && is_static_return(&parent_native_return.type_union))
                        || union_comparator::is_contained(
                            codebase,
                            &child_native_return.type_union,
                            &parent_native_return.type_union,
                        ) && union_comparator::is_contained(
                            codebase,
                            &parent_native_return.type_union,
                            &child_native_return.type_union,
                        )
                });

                if child_is_more_specific
                    && !child_matches_parent_native
                    && !drops_late_static(&type_union, &child_native_return.type_union)
                {
                    child_native_return.type_union.clone()
                } else {
                    let type_union = if !child_native_return.type_union.accepts_null() && type_union.has_null() {
                        type_union.to_non_nullable()
                    } else {
                        type_union
                    };

                    narrow_inherited_iterable_to_array(&child_native_return.type_union, &type_union, codebase)
                        .or_else(|| keep_members_fitting_native(&child_native_return.type_union, &type_union, codebase))
                        .unwrap_or(type_union)
                }
            } else {
                type_union
            };

            let return_type = TypeMetadata { type_union: narrowed_type, span, from_docblock, inferred: true };
            Some(if child_native_return_is_user_defined {
                merge_return_type_with_native(return_type, child_native_return)
            } else {
                return_type
            })
        } else {
            None
        };

    Some(MethodInheritance {
        child_method_id,
        return_type: narrowed_return,
        params_to_inherit,
        param_types: substituted_param_types,
        param_out_types: substituted_param_out_types,
        template_types: parent_templates_to_apply,
        thrown_types: parent_thrown_to_apply,
        clear_inferred_assertions: should_clear_inferred_assertions,
        assertions: parent_assertions_to_apply,
        if_true_assertions: parent_if_true_assertions_to_apply,
        if_false_assertions: parent_if_false_assertions_to_apply,
        extra_parameters,
    })
}

/// A conditional return type reads parameters by name, so an override that renames them needs the new names.
fn rename_conditional_parameters(union: &TUnion, renamed: &[(Word, Word)]) -> TUnion {
    union.clone_with_types(
        union
            .types
            .iter()
            .map(|atomic| match atomic {
                TAtomic::Variable(name) => renamed
                    .iter()
                    .find(|(parent, _)| parent == name)
                    .map_or_else(|| atomic.clone(), |(_, child)| TAtomic::Variable(*child)),
                TAtomic::Conditional(conditional) => {
                    let mut conditional = conditional.clone();
                    for part in [
                        &mut conditional.subject,
                        &mut conditional.target,
                        &mut conditional.then,
                        &mut conditional.otherwise,
                    ] {
                        *part = Arc::new(rename_conditional_parameters(part, renamed));
                    }

                    TAtomic::Conditional(conditional)
                }
                atomic => atomic.clone(),
            })
            .collect::<Vec<_>>(),
    )
}

fn apply_method_inheritance(codebase: &mut CodebaseMetadata, inheritance: MethodInheritance) {
    let Some(child_method) = codebase.function_likes.get_mut(&inheritance.child_method_id) else {
        return;
    };

    child_method.parameters.extend(inheritance.extra_parameters);

    if let Some(narrowed_return) = inheritance.return_type {
        child_method.return_type_metadata = Some(narrowed_return);
    }

    for (i, substituted_param) in inheritance.param_types.into_iter().enumerate() {
        if inheritance.params_to_inherit.get(i).copied() == Some(true)
            && let Some(child_param) = child_method.parameters.get_mut(i)
            && let Some((type_union, span, from_docblock)) = substituted_param
        {
            child_param.type_metadata = Some(TypeMetadata { type_union, span, from_docblock, inferred: true });
            child_param.add_null_from_null_default();
        }
    }

    for (child_param, (parent_out_type, parent_is_variadic)) in
        child_method.parameters.iter_mut().zip(inheritance.param_out_types)
    {
        if let Some(parent_out_type) = parent_out_type
            && (parent_is_variadic || !child_param.flags.is_variadic())
            && child_param.out_type.is_none()
            && !child_param.type_metadata.as_ref().is_some_and(|metadata| metadata.from_docblock && !metadata.inferred)
        {
            child_param.out_type = Some(parent_out_type);
        }
    }

    if let Some(parent_templates) = inheritance.template_types {
        child_method.template_types = parent_templates;
    }

    if let Some(parent_thrown) = inheritance.thrown_types {
        child_method.thrown_types = parent_thrown;
    }

    if inheritance.clear_inferred_assertions {
        child_method.assertions.clear();
        child_method.if_true_assertions.clear();
        child_method.if_false_assertions.clear();
        child_method.assertions_inferred = false;
    }

    if let Some(parent_asserts) = inheritance.assertions {
        child_method.assertions = parent_asserts;
    }

    if let Some(parent_true_asserts) = inheritance.if_true_assertions {
        child_method.if_true_assertions = parent_true_asserts;
    }

    if let Some(parent_false_asserts) = inheritance.if_false_assertions {
        child_method.if_false_assertions = parent_false_asserts;
    }
}

pub fn inherit_property_docblocks(
    codebase: &mut CodebaseMetadata,
    safe_symbols: &WordSet,
    dirty_classes: Option<&WordSet>,
    parallel: bool,
) {
    let mut inheritance_work: Vec<(usize, Word, Word, Word)> = Vec::new();

    if let Some(dirty) = dirty_classes {
        let mut targets = dirty.clone();
        for class_name in dirty {
            if let Some(descendants) = codebase.all_class_like_descendants.get(class_name) {
                targets.extend(descendants.iter().copied());
            }
        }

        for class_name in &targets {
            if !safe_symbols.is_empty() && safe_symbols.contains(class_name) {
                continue;
            }

            if let Some(class_metadata) = codebase.class_likes.get(class_name) {
                collect_property_inheritance_work(
                    *class_name,
                    class_metadata,
                    &codebase.class_likes,
                    &mut inheritance_work,
                );
            }
        }
    } else if parallel && codebase.class_likes.len() >= 1024 && rayon::current_num_threads() > 1 {
        inheritance_work = collect_parallel_inheritance_work(codebase, safe_symbols, |name, metadata, work| {
            collect_property_inheritance_work(name, metadata, &codebase.class_likes, work);
        });
    } else {
        for (class_name, class_metadata) in &codebase.class_likes {
            if !safe_symbols.is_empty() && safe_symbols.contains(class_name) {
                continue;
            }

            collect_property_inheritance_work(
                *class_name,
                class_metadata,
                &codebase.class_likes,
                &mut inheritance_work,
            );
        }
    }

    inheritance_work.sort_by_key(|work| work.0);

    apply_property_inheritance_work(codebase, inheritance_work);
}

fn collect_property_inheritance_work(
    class_name: Word,
    class_metadata: &crate::metadata::class_like::ClassLikeMetadata,
    class_likes: &WordMap<Box<crate::metadata::class_like::ClassLikeMetadata>>,
    inheritance_work: &mut Vec<(usize, Word, Word, Word)>,
) {
    let depth = class_metadata.all_parent_classes.len() + class_metadata.all_parent_interfaces.len();
    for (property_name, parent_ids) in &class_metadata.overridden_property_ids {
        let mut parent_class = None;
        let mut visited = vec![class_metadata.name];
        let mut current = class_metadata.direct_parent_class;
        while let Some(name) = current {
            if visited.contains(&name) {
                break;
            }

            visited.push(name);
            if parent_ids.contains(&name) {
                parent_class = Some(name);
                break;
            }
            current = class_likes.get(&name).and_then(|m| m.direct_parent_class);
        }
        if parent_class.is_none() {
            for trait_name in &class_metadata.used_traits {
                if parent_ids.contains(trait_name) {
                    parent_class = Some(*trait_name);
                    break;
                }
            }
        }
        if parent_class.is_none()
            && let Some(declaring_class) = parent_ids.iter().next()
        {
            parent_class = Some(*declaring_class);
        }

        if let Some(parent_class) = parent_class {
            inheritance_work.push((depth, class_name, *property_name, parent_class));
        }
    }
}

fn apply_property_inheritance_work(codebase: &mut CodebaseMetadata, inheritance_work: Vec<(usize, Word, Word, Word)>) {
    for (_, class_name, property_name, parent_class) in inheritance_work {
        let Some(parent_metadata) = codebase.class_likes.get(&parent_class) else { continue };
        let Some(parent_property) = parent_metadata.properties.get(&property_name) else { continue };

        let parent_type = parent_property.type_metadata.as_ref();
        let parent_native = parent_property.type_declaration_metadata.as_ref();
        let Some(parent_docblock) = parent_type.filter(|m| m.from_docblock) else {
            continue;
        };

        let Some(child_metadata) = codebase.class_likes.get(&class_name) else { continue };
        let Some(child_property) = child_metadata.properties.get(&property_name) else { continue };
        if child_property.type_metadata.as_ref().is_some_and(|metadata| metadata.from_docblock && !metadata.inferred) {
            continue;
        }

        let parent_template_params = child_metadata.template_extended_parameters.get(&parent_class);

        let template_result = parent_template_params.filter(|parameters| !parameters.is_empty()).map(|parameters| {
            let mut result = TemplateResult::default();
            for (template_name, concrete_type) in parameters {
                result.add_lower_bound(*template_name, GenericParent::ClassLike(parent_class), concrete_type.clone());
            }
            result
        });

        let mut substituted_type = if let Some(template_result) = template_result.as_ref() {
            inferred_type_replacer::replace(&parent_docblock.type_union, template_result, codebase)
        } else {
            parent_docblock.type_union.clone()
        };

        let self_class = if parent_metadata.kind.is_trait() {
            child_metadata.all_parent_classes.iter().copied().find(|ancestor| {
                codebase.class_likes.get(ancestor).is_some_and(|ancestor| ancestor.used_traits.contains(&parent_class))
            })
        } else {
            Some(parent_class)
        }
        .and_then(|self_class| codebase.class_likes.get(&self_class));

        let names_self = |name: &[u8]| {
            name.eq_ignore_ascii_case(b"self")
                || (parent_metadata.kind.is_trait() && name.eq_ignore_ascii_case(parent_metadata.name.as_bytes()))
        };

        if let Some(self_class) = self_class
            && substituted_type.types.iter().any(|atomic| {
                matches!(atomic, TAtomic::Object(TObject::Named(named))
                    if names_self(named.name.as_bytes()) || named.name.as_bytes().eq_ignore_ascii_case(b"parent"))
            })
        {
            let parent_of_self = self_class
                .direct_parent_class
                .and_then(|parent| codebase.class_likes.get(&parent))
                .map(|parent| parent.original_name);

            for atomic in substituted_type.types.to_mut() {
                if let TAtomic::Object(TObject::Named(named)) = atomic {
                    if names_self(named.name.as_bytes()) {
                        named.name = self_class.original_name;
                    } else if named.name.as_bytes().eq_ignore_ascii_case(b"parent")
                        && let Some(parent_of_self) = parent_of_self
                    {
                        named.name = parent_of_self;
                    }
                }
            }
        }

        let mut inherited = TypeMetadata::from_docblock(substituted_type, parent_docblock.span);

        if !should_inherit_docblock_type(
            parent_native.map(|metadata| &metadata.type_union),
            Some(&inherited),
            child_property.type_declaration_metadata.as_ref().map(|metadata| &metadata.type_union),
            child_property.type_metadata.as_ref().filter(|metadata| metadata.from_docblock),
            true,
            false,
            codebase,
        ) {
            continue;
        }

        let Some(child_metadata) = codebase.class_likes.get_mut(&class_name) else { continue };
        let Some(child_property) = child_metadata.properties.get_mut(&property_name) else { continue };

        inherited.inferred = true;
        let is_promoted = child_property.flags.is_promoted_property();
        child_property.type_metadata = Some(inherited.clone());

        if is_promoted
            && let Some(constructor) = codebase.function_likes.get_mut(&(class_name, word("__construct")))
            && let Some(parameter) =
                constructor.parameters.iter_mut().find(|parameter| parameter.name.0 == property_name)
            && !parameter.type_metadata.as_ref().is_some_and(|metadata| metadata.from_docblock)
        {
            parameter.type_metadata = Some(inherited);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use foldhash::HashSet;
    use mago_allocator::LocalArena;
    use mago_database::file::File;
    use mago_names::resolver::NameResolver;
    use mago_php_version::PHPVersion;
    use mago_syntax::parser::parse_file;
    use mago_word::WordSet;
    use mago_word::word;

    use crate::populator::populate_codebase;
    use crate::reference::SymbolReferences;
    use crate::scanner::scan_program;
    use crate::ttype::TType;

    #[test]
    fn method_docblocks_keep_explicit_types_and_inherit_needed_types() {
        let source = b"<?php
class ParentFailure {}
class ChildFailure {}
/** @template T */
class GenericParent {
    /**
     * @param T $value
     * @param array{unused: T} $unused
     * @return T
     * @throws ParentFailure
     * @mago-assert T $value
     */
    public function convert($value, $unused = []) { return $value; }
}
/** @extends GenericParent<string> */
class InheritedChild extends GenericParent {
    public function convert($value) { return $value; }
}
/** @extends GenericParent<string> */
class ExplicitChild extends GenericParent {
    /**
     * @param int $value
     * @return int
     * @throws ChildFailure
     * @mago-assert int $value
     */
    public function convert($value) { return $value; }
}
class NoOverride extends InheritedChild {}
class Grandchild extends InheritedChild {
    public function convert($value) { return $value; }
}
";
        let file = File::ephemeral(Cow::Borrowed(b"docblocks.php"), Cow::Borrowed(source));
        let arena = LocalArena::new();
        let program = parse_file(&arena, &file);
        assert!(!program.has_errors(), "docblock fixture did not parse: {:?}", program.errors);
        let names = NameResolver::new(&arena).resolve(program);
        let mut codebase = scan_program(&arena, &file, program, &names, PHPVersion::LATEST);
        let mut references = SymbolReferences::new();
        populate_codebase(&mut codebase, &mut references, WordSet::default(), HashSet::default());

        let method_name = word("convert");
        for class_name in [word("inheritedchild"), word("grandchild")] {
            let Some(method) = codebase.function_likes.get(&(class_name, method_name)) else {
                panic!("missing inherited method");
            };
            let Some(return_type) = method.return_type_metadata.as_ref() else {
                panic!("missing inherited return type");
            };
            let Some(parameter_type) = method.parameters[0].type_metadata.as_ref() else {
                panic!("missing inherited parameter");
            };
            assert_eq!(return_type.type_union.get_id(), word("string"), "the return template must resolve");
            assert_eq!(parameter_type.type_union.get_id(), word("string"), "the parameter template must resolve");
            assert!(return_type.inferred && return_type.from_docblock, "the return must retain inherited flags");
            assert!(
                parameter_type.inferred && parameter_type.from_docblock,
                "the parameter must retain inherited flags"
            );
            assert_eq!(method.parameters.len(), 1, "inheritance must not add the missing parameter");
            assert_eq!(method.thrown_types.len(), 1, "the child must inherit the parent's throws");
            assert!(!method.assertions.is_empty(), "the child must inherit assertions");
        }

        let Some(explicit) = codebase.function_likes.get(&(word("explicitchild"), method_name)) else {
            panic!("missing override");
        };
        let Some(return_type) = explicit.return_type_metadata.as_ref() else {
            panic!("missing explicit return type");
        };
        let Some(parameter_type) = explicit.parameters[0].type_metadata.as_ref() else {
            panic!("missing explicit parameter");
        };
        assert_eq!(return_type.type_union.get_id(), word("int"), "the explicit return must remain");
        assert_eq!(parameter_type.type_union.get_id(), word("int"), "the explicit parameter must remain");
        assert!(!return_type.inferred && !parameter_type.inferred, "explicit types must keep their flags");
        assert_eq!(explicit.thrown_types.len(), 1, "explicit throws must remain");
        assert_eq!(explicit.thrown_types[0].type_union.get_id(), word("ChildFailure"), "explicit throws must win");
        assert!(
            !codebase.function_likes.contains_key(&(word("nooverride"), method_name)),
            "inheritance must not add a missing method"
        );
    }
}
