use foldhash::fast::FixedState;
use mago_word::Word;
use mago_word::WordSet;

use crate::metadata::CodebaseMetadata;

pub fn sort_class_likes(codebase: &CodebaseMetadata, class_likes_to_repopulate: &WordSet) -> Vec<Word> {
    let mut sorted = Vec::with_capacity(class_likes_to_repopulate.len());
    let mut seen = WordSet::with_capacity_and_hasher(class_likes_to_repopulate.len(), FixedState::default());

    for class_like in class_likes_to_repopulate {
        visit(*class_like, codebase, class_likes_to_repopulate, &mut seen, &mut sorted);
    }

    sorted
}

#[inline]
fn dependency_to_repopulate(
    dependency: Word,
    codebase: &CodebaseMetadata,
    class_likes_to_repopulate: &WordSet,
) -> Option<Word> {
    if class_likes_to_repopulate.contains(&dependency) {
        return Some(dependency);
    }

    if codebase.class_like_aliases.is_empty() || codebase.class_likes.contains_key(&dependency) {
        return None;
    }

    codebase.class_like_aliases.get(&dependency).copied().filter(|actual| class_likes_to_repopulate.contains(actual))
}

fn visit(
    class_like: Word,
    codebase: &CodebaseMetadata,
    class_likes_to_repopulate: &WordSet,
    seen: &mut WordSet,
    sorted: &mut Vec<Word>,
) {
    if !seen.insert(class_like) {
        return;
    }

    if let Some(metadata) = codebase.class_likes.get(&class_like) {
        if let Some(parent) = metadata
            .direct_parent_class
            .and_then(|parent| dependency_to_repopulate(parent, codebase, class_likes_to_repopulate))
        {
            visit(parent, codebase, class_likes_to_repopulate, seen, sorted);
        }

        for trait_name in &metadata.used_traits {
            if let Some(trait_name) = dependency_to_repopulate(*trait_name, codebase, class_likes_to_repopulate) {
                visit(trait_name, codebase, class_likes_to_repopulate, seen, sorted);
            }
        }

        for interface_name in &metadata.direct_parent_interfaces {
            if let Some(interface_name) = dependency_to_repopulate(*interface_name, codebase, class_likes_to_repopulate)
            {
                visit(interface_name, codebase, class_likes_to_repopulate, seen, sorted);
            }
        }

        for required in &metadata.require_extends {
            if let Some(required) = dependency_to_repopulate(*required, codebase, class_likes_to_repopulate)
                && !inherits(required, class_like, codebase, class_likes_to_repopulate)
            {
                visit(required, codebase, class_likes_to_repopulate, seen, sorted);
            }
        }

        for required in &metadata.require_implements {
            if let Some(required) = dependency_to_repopulate(*required, codebase, class_likes_to_repopulate)
                && !inherits(required, class_like, codebase, class_likes_to_repopulate)
            {
                visit(required, codebase, class_likes_to_repopulate, seen, sorted);
            }
        }

        for (source_class_name, _, _) in metadata.imported_type_aliases.values() {
            if let Some(source_class_name) =
                dependency_to_repopulate(*source_class_name, codebase, class_likes_to_repopulate)
            {
                visit(source_class_name, codebase, class_likes_to_repopulate, seen, sorted);
            }
        }
    }

    sorted.push(class_like);
}

fn inherits(
    class_like: Word,
    ancestor: Word,
    codebase: &CodebaseMetadata,
    class_likes_to_repopulate: &WordSet,
) -> bool {
    let mut pending = vec![class_like];
    let mut walked = WordSet::default();
    while let Some(name) = pending.pop() {
        if name == ancestor {
            return true;
        }

        if !walked.insert(name) {
            continue;
        }

        let Some(metadata) = codebase.class_likes.get(&name) else {
            continue;
        };

        pending.extend(
            metadata
                .direct_parent_class
                .iter()
                .chain(&metadata.used_traits)
                .chain(&metadata.direct_parent_interfaces)
                .filter_map(|dependency| dependency_to_repopulate(*dependency, codebase, class_likes_to_repopulate)),
        );
    }

    false
}
