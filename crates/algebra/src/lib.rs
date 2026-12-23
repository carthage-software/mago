use std::hash::BuildHasher;
use std::hash::Hash;
use std::ops::Deref;
use std::rc::Rc;

use foldhash::HashMap;
use foldhash::HashSet;
use foldhash::HashSetExt;
use foldhash::fast::FixedState;
use indexmap::IndexMap;

use mago_codex::assertion::Assertion;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::r#enum::TEnum;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_span::Span;
use mago_word::Word;
use mago_word::WordSet;

use crate::assertion_set::AssertionSet;
use crate::clause::Clause;

pub mod assertion_set;
pub mod clause;
pub mod saturated;

/// An ordered assertion map keyed by interned names or assertion hashes.
pub type AssertionMap<K, V> = IndexMap<K, V, FixedState>;

pub type SatisfyingAssignments = AssertionMap<Word, AssertionSet>;
pub type ActiveTruths = AssertionMap<Word, HashSet<usize>>;

/// Default maximum clauses during CNF saturation.
pub const DEFAULT_SATURATION_COMPLEXITY: u16 = 8_192;

/// From this many clauses, saturation finds resolution and absorption partners through an index of literals
/// instead of comparing every pair.
const INDEXED_SATURATION_LENGTH: usize = 32;

/// Default maximum clauses per side in disjunction operations.
pub const DEFAULT_DISJUNCTION_COMPLEXITY: u16 = 4_096;

/// Default maximum cumulative complexity during negation.
pub const DEFAULT_NEGATION_COMPLEXITY: u16 = 4_096;

/// Default upper limit for consensus optimization.
pub const DEFAULT_CONSENSUS_LIMIT: u16 = 256;

/// Configuration thresholds for CNF formula operations.
///
/// These thresholds control how deeply the analyzer will explore complex logical formulas.
/// Higher values allow more precise analysis but may significantly increase analysis time.
/// Lower values improve speed but may reduce precision on complex conditional code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlgebraThresholds {
    /// Maximum number of clauses to process during saturation (default: 8192).
    ///
    /// Controls how many clauses the simplification algorithm will work with.
    /// If exceeded, saturation returns an empty result to avoid performance issues.
    pub saturation_complexity: u16,

    /// Maximum number of clauses per side in disjunction operations (default: 4096).
    ///
    /// Controls the complexity limit for OR operations between clause sets.
    /// If either side exceeds this, the disjunction returns an empty result.
    pub disjunction_complexity: u16,

    /// Maximum cumulative complexity during negation (default: 4096).
    ///
    /// Controls how complex the negation of a formula can become.
    /// If exceeded, negation returns None to avoid exponential blowup.
    pub negation_complexity: u16,

    /// Upper limit for consensus optimization (default: 256).
    ///
    /// Controls when the consensus rule is applied during saturation.
    /// Only applies when clause count is between 3 and this limit.
    pub consensus_limit: u16,
}

impl Default for AlgebraThresholds {
    #[inline]
    fn default() -> Self {
        Self {
            saturation_complexity: DEFAULT_SATURATION_COMPLEXITY,
            disjunction_complexity: DEFAULT_DISJUNCTION_COMPLEXITY,
            negation_complexity: DEFAULT_NEGATION_COMPLEXITY,
            consensus_limit: DEFAULT_CONSENSUS_LIMIT,
        }
    }
}

/// Reduces a set of CNF clauses by exhaustively applying logical simplification rules.
///
/// This function takes a set of clauses and "saturates" it by applying inference and
/// simplification rules until a fixed point is reached. The goal is to produce a
/// logically equivalent but simpler set of clauses.
///
/// ## Logic
///
/// The function applies several logical rules in a single pass:
///
/// 1. **Resolution**: Identifies clauses of the form `(P ∨ A)` and `(P ∨ ¬A)` and resolves
///    them to a new clause `P`.
/// 2. **Unit Propagation**: If a unit clause `(A)` exists, it simplifies any other clause
///    containing `¬A`. For example, `(A)` and `(¬A ∨ B)` becomes `(B)`.
/// 3. **Absorption**: Removes redundant clauses. A clause is redundant if another clause
///    that is a strict subset of it exists. For example, `(A ∨ B)` is removed if `(A)` exists.
/// 4. **Consensus**: Removes redundant consensus clauses. If `(A ∨ X)` and `(¬A ∨ Y)` exist,
///    their consensus is `(X ∨ Y)`. If `(X ∨ Y)` also exists in the set, it is removed
///    as it is logically redundant.
///
/// # Time Complexity
///
/// O(N² × K) where N = number of clauses, K = average variables per clause.
/// In practice, N is typically small (10-50 clauses), making the quadratic loops fast.
/// The function uses index-based tracking to avoid expensive Clause cloning.
///
/// # Arguments
///
/// * `clauses` - A slice of clauses to be simplified.
///
/// # Returns
///
/// A new `Vec<Clause>` containing the simplified, owned clauses.
#[inline]
pub fn saturate_clauses<'clause>(
    clauses: impl IntoIterator<Item = &'clause Clause>,
    thresholds: &AlgebraThresholds,
) -> Vec<Clause> {
    saturate_clause_handles(clauses.into_iter().map(ClauseHandle::Borrowed), thresholds)
        .into_iter()
        .map(|clause| match clause {
            ClauseHandle::Borrowed(clause) => clause.clone(),
            ClauseHandle::Shared(clause) => Rc::unwrap_or_clone(clause),
        })
        .collect()
}

/// Simplify shared clauses, keeping each unchanged clause in its existing allocation.
#[inline]
pub fn saturate_shared_clauses(
    clauses: impl IntoIterator<Item = Rc<Clause>>,
    thresholds: &AlgebraThresholds,
) -> Vec<Rc<Clause>> {
    saturate_clause_handles(clauses.into_iter().map(ClauseHandle::Shared), thresholds)
        .into_iter()
        .map(|clause| match clause {
            ClauseHandle::Borrowed(clause) => Rc::new(clause.clone()),
            ClauseHandle::Shared(clause) => clause,
        })
        .collect()
}

enum ClauseHandle<'clause> {
    Borrowed(&'clause Clause),
    Shared(Rc<Clause>),
}

impl Deref for ClauseHandle<'_> {
    type Target = Clause;

    fn deref(&self) -> &Clause {
        match self {
            Self::Borrowed(clause) => clause,
            Self::Shared(clause) => clause,
        }
    }
}

fn infer_common_consequences(clauses: &[ClauseHandle<'_>]) -> Vec<Clause> {
    let mut implications: HashMap<_, AssertionMap<_, _>> = HashMap::default();
    let mut known = HashSet::default();

    for clause in clauses {
        if !clause.reconcilable || clause.wedge {
            continue;
        }

        let mut entries = clause.possibilities.iter();
        let Some(first) = entries.next() else {
            continue;
        };

        if clause.possibilities.len() == 1
            && first.1.len() == 1
            && let Some((hash, _)) = first.1.first()
        {
            known.insert((*first.0, *hash));
        }

        let Some(second) = entries.next() else {
            continue;
        };

        if entries.next().is_some() || first.1.len() != 1 || second.1.len() != 1 {
            continue;
        }

        for ((variable, assertions), (consequence_variable, consequences)) in [(first, second), (second, first)] {
            let (Some((_, assertion)), Some((hash, consequence))) = (assertions.first(), consequences.first()) else {
                continue;
            };

            let negated = assertion.get_negation();
            if !assertion.is_negation_of(&negated) {
                continue;
            }

            implications
                .entry((*variable, negated.to_hash()))
                .or_default()
                .insert((*consequence_variable, *hash), consequence);
        }
    }

    let mut inferred = Vec::new();
    for clause in clauses {
        if !clause.reconcilable || clause.wedge {
            continue;
        }

        let Some((variable, assertions)) = clause.possibilities.first() else {
            continue;
        };

        if clause.possibilities.len() == 1 && assertions.len() == 1 {
            continue;
        }

        let Some((hash, _)) = assertions.first() else {
            continue;
        };

        let Some(candidates) = implications.get(&(*variable, *hash)) else {
            continue;
        };

        for (&candidate, &assertion) in candidates {
            if known.contains(&candidate)
                || !clause.possibilities.iter().all(|(variable, assertions)| {
                    assertions.keys().all(|hash| {
                        implications
                            .get(&(*variable, *hash))
                            .is_some_and(|consequences| consequences.contains_key(&candidate))
                    })
                })
            {
                continue;
            }

            known.insert(candidate);
            inferred.push(Clause::new(
                AssertionMap::from_iter([(candidate.0, AssertionMap::from_iter([(candidate.1, assertion.clone())]))]),
                clause.condition_span,
                clause.span,
                Some(false),
                Some(true),
                Some(clause.generated),
            ));
        }
    }

    inferred
}

fn saturate_clause_handles<'clause>(
    clauses: impl IntoIterator<Item = ClauseHandle<'clause>>,
    thresholds: &AlgebraThresholds,
) -> Vec<ClauseHandle<'clause>> {
    fn saturate_clauses_inner(
        unique_clauses: Vec<ClauseHandle<'_>>,
        saturation_complexity: usize,
        consensus_limit: usize,
    ) -> (Vec<ClauseHandle<'_>>, bool) {
        let unique_clauses_len = unique_clauses.len();
        if unique_clauses_len == 0 || unique_clauses_len > saturation_complexity {
            // If the complexity is too high, or there are no clauses, return an empty set.
            return (vec![], false);
        }

        if unique_clauses_len == 1 {
            return (unique_clauses, false);
        }

        if unique_clauses_len == 2
            && unique_clauses[0].possibilities.len() == 1
            && unique_clauses[1].possibilities.len() == 1
            && unique_clauses[0].possibilities.first().map(|(key, _)| key)
                != unique_clauses[1].possibilities.first().map(|(key, _)| key)
        {
            return (unique_clauses, false);
        }

        let mut removed_indices: Vec<bool> = vec![false; unique_clauses_len];
        let mut added_clauses: Vec<Clause> = Vec::new();
        let mut propagated_units = false;
        // Link clauses with matching key sets in input order. Hash collisions still
        // reach the exact comparison below. Resolution needs at least two variables.
        let hasher = FixedState::default();
        let indexed = unique_clauses_len >= INDEXED_SATURATION_LENGTH;
        let mut next_matching_clause = vec![usize::MAX; unique_clauses_len];
        let mut key_groups = if indexed { vec![None; unique_clauses_len] } else { Vec::new() };
        let mut first_by_keys = HashMap::default();
        for (index, clause) in unique_clauses.iter().enumerate().rev() {
            if clause.reconcilable && !clause.wedge && clause.possibilities.len() > 1 {
                let hash = clause.possibilities.keys().fold(0, |hash, key| hash ^ hasher.hash_one(key));
                let key_group = (clause.possibilities.len(), hash);
                if indexed {
                    key_groups[index] = Some(key_group);
                }

                next_matching_clause[index] = first_by_keys.insert(key_group, index).unwrap_or(usize::MAX);
            }
        }

        // For many clauses, the clauses that hold each single literal, so resolution only looks at the clauses that
        // hold the negation of one of its literals.
        let single_literal_clauses = indexed.then(|| {
            let mut single_literal_clauses: HashMap<(Word, u64), Vec<usize>> = HashMap::default();
            for (index, clause) in unique_clauses.iter().enumerate() {
                if key_groups[index].is_none() {
                    continue;
                }

                for (&variable, assertions) in &clause.possibilities {
                    if let Some((&hash, _)) = assertions.first().filter(|_| assertions.len() == 1) {
                        single_literal_clauses.entry((variable, hash)).or_default().push(index);
                    }
                }
            }

            single_literal_clauses
        });

        // Pre-built index of every (var, possibility-hash) pair that appears
        // anywhere in the input clauses. Unit propagation needs to know
        // whether *any* clause contains the negation of a simple clause's
        // literal; without this index that check is an O(N) scan repeated
        // for every simple clause, which is the dominant O(N^2) cost on big
        // match expressions where every arm condition contributes a unit
        // clause that has no negation in the set.
        let mut literal_index: HashSet<(Word, u64)> = HashSet::with_capacity(unique_clauses_len * 2);
        let mut single_value_variables = WordSet::default();
        for clause in &unique_clauses {
            if !clause.reconcilable || clause.wedge {
                continue;
            }
            let is_disjunction = clause.possibilities.len() > 1
                || clause.possibilities.values().any(|possibilities| possibilities.len() > 1);
            for (var_id, possibilities) in &clause.possibilities {
                for (hash, assertion) in possibilities {
                    literal_index.insert((*var_id, *hash));
                    if is_disjunction && single_value(assertion).is_some() {
                        single_value_variables.insert(*var_id);
                    }
                }
            }
        }

        // Main simplification loop for resolution and unit propagation.
        'outer: for (clause_a_idx, clause_a) in unique_clauses.iter().enumerate() {
            if !clause_a.reconcilable || clause_a.wedge {
                continue;
            }

            let is_clause_a_simple = clause_a.possibilities.len() == 1
                && clause_a.possibilities.values().next().is_some_and(|p| p.len() == 1);

            if is_clause_a_simple {
                // This is unit propagation: (A) & (!A | B) => (B)
                // `clause_a` is the unit clause (A).
                let Some((&clause_var, var_possibilities)) = clause_a.possibilities.iter().next() else {
                    continue;
                };

                let Some((&only_hash, only_type)) = var_possibilities.iter().next() else {
                    continue;
                };

                let negated_hash = cached_negated_hash(only_hash, only_type);
                // A type that cannot be null also rules out `is null` on the same variable.
                let null_hash = excludes_null(only_type).then(is_null_hash);
                let only_value = single_value(only_type).filter(|_| single_value_variables.contains(&clause_var));
                let contradicts = |hash: u64| hash == negated_hash || null_hash == Some(hash);
                let rules_out = |assertion: &Assertion| {
                    only_value
                        .is_some_and(|only_value| single_value(assertion).is_some_and(|value| value != only_value))
                };

                // Fast path: if no clause anywhere in the set contains the
                // negation of this literal, the inner scan can't possibly do
                // anything. This collapses the dominant O(N^2) cost to O(N)
                // when most simple clauses have no contradicting partner.
                if !literal_index.contains(&(clause_var, negated_hash))
                    && !null_hash.is_some_and(|hash| literal_index.contains(&(clause_var, hash)))
                    && only_value.is_none()
                {
                    continue;
                }

                // Simple O(N) scan - fast for typical small N
                for (clause_b_idx, clause_b) in unique_clauses.iter().enumerate() {
                    if clause_a_idx == clause_b_idx || removed_indices[clause_b_idx] {
                        continue;
                    }

                    if !clause_b.reconcilable || clause_b.wedge {
                        continue;
                    }

                    // Check if clause_b contains the negated literal
                    let Some(matching_clause_possibilities) = clause_b.possibilities.get(&clause_var) else {
                        continue;
                    };

                    let contradicted = matching_clause_possibilities
                        .iter()
                        .filter(|&(&hash, assertion)| contradicts(hash) || rules_out(assertion))
                        .count();
                    if contradicted == 0
                        || (contradicted == matching_clause_possibilities.len()
                            && clause_b.possibilities.len() == 1
                            && !matching_clause_possibilities.keys().any(|&hash| contradicts(hash)))
                    {
                        continue;
                    }

                    removed_indices[clause_b_idx] = true;
                    propagated_units = true;

                    if matching_clause_possibilities.len() == contradicted {
                        if let Some(updated_clause) = clause_b.remove_possibilities(clause_var) {
                            added_clauses.push(updated_clause);
                        }
                    } else {
                        let clause_var_possibilities = matching_clause_possibilities
                            .iter()
                            .filter(|&(&hash, assertion)| !contradicts(hash) && !rules_out(assertion))
                            .map(|(&hash, assertion)| (hash, assertion.clone()))
                            .collect();
                        let updated_clause = clause_b.add_possibility(clause_var, clause_var_possibilities);
                        added_clauses.push(updated_clause);
                    }
                }
            } else {
                let mut resolves_completely = |clause_b_idx: usize| {
                    if removed_indices[clause_b_idx] {
                        return false;
                    }

                    let clause_b = &unique_clauses[clause_b_idx];

                    let mut opposing_key = None;
                    for (index, (&key, a_possibilities)) in clause_a.possibilities.iter().enumerate() {
                        let b_possibilities = clause_b
                            .possibilities
                            .get_index(index)
                            .filter(|(candidate, _)| **candidate == key)
                            .map(|(_, possibilities)| possibilities)
                            .or_else(|| clause_b.possibilities.get(&key));

                        let Some(b_possibilities) = b_possibilities else {
                            return false;
                        };

                        if index_keys_match(a_possibilities, b_possibilities) {
                            continue;
                        }

                        if a_possibilities.len() != 1
                            || b_possibilities.len() != 1
                            || !a_possibilities
                                .values()
                                .next()
                                .is_some_and(|a| b_possibilities.values().next().is_some_and(|b| a.is_negation_of(b)))
                            || opposing_key.replace(key).is_some()
                        {
                            return false;
                        }
                    }

                    let Some(key_to_remove) = opposing_key else {
                        return false;
                    };

                    removed_indices[clause_a_idx] = true;
                    match clause_a.remove_possibilities(key_to_remove) {
                        Some(new_clause) => {
                            added_clauses.push(new_clause);
                            false
                        }
                        None => true,
                    }
                };

                if let Some(single_literal_clauses) = &single_literal_clauses {
                    let mut candidates = clause_a
                        .possibilities
                        .iter()
                        .filter_map(|(&variable, assertions)| {
                            let (&hash, assertion) = assertions.first().filter(|_| assertions.len() == 1)?;

                            single_literal_clauses.get(&(variable, cached_negated_hash(hash, assertion)))
                        })
                        .flatten()
                        .copied()
                        .filter(|&clause_b_idx| {
                            clause_b_idx > clause_a_idx && key_groups[clause_b_idx] == key_groups[clause_a_idx]
                        })
                        .collect::<Vec<_>>();
                    candidates.sort_unstable();
                    candidates.dedup();

                    for clause_b_idx in candidates {
                        if resolves_completely(clause_b_idx) {
                            continue 'outer;
                        }
                    }
                } else {
                    let mut next = next_matching_clause[clause_a_idx];
                    while next != usize::MAX {
                        let clause_b_idx = next;
                        next = next_matching_clause[clause_b_idx];
                        if resolves_completely(clause_b_idx) {
                            continue 'outer;
                        }
                    }
                }
            }
        }

        if unique_clauses_len > 2 && unique_clauses_len < consensus_limit && !first_by_keys.is_empty() {
            added_clauses.extend(infer_common_consequences(&unique_clauses));
        }

        let mut combined_clauses = unique_clauses;
        let mut index = 0;
        combined_clauses.retain(|_| {
            let keep = !removed_indices[index];
            index += 1;
            keep
        });

        if !added_clauses.is_empty() {
            let mut seen_hashes: HashSet<u32> = combined_clauses.iter().map(|clause| clause.hash).collect();
            for clause in added_clauses {
                if seen_hashes.insert(clause.hash) {
                    combined_clauses.push(ClauseHandle::Shared(Rc::new(clause)));
                }
            }
        }

        // Absorption rule: remove redundant clauses. e.g., (A | B) is redundant if A exists.
        // A clause `a` is redundant if a smaller clause `b` exists that is a subset of `a`.
        //
        // Fast path: when every clause has exactly one variable in its possibilities map,
        // no clause can be a strict subset of another (the strict-subset check requires
        // `b.size < a.size`, which is impossible when both sizes equal 1). Skipping the
        // O(N²) outer/inner walk is what brings exhaustive `match` analysis down from
        // cubic to linear in the arm count.
        let all_combined_size_one =
            combined_clauses.iter().all(|c| c.wedge || !c.reconcilable || c.possibilities.len() == 1);

        let mut simplified_clauses = if all_combined_size_one {
            combined_clauses
        } else {
            let variable_masks: Vec<u64> = combined_clauses
                .iter()
                .map(|clause| {
                    clause
                        .possibilities
                        .keys()
                        .fold(0, |mask, key| mask | 1u64.rotate_left(hasher.hash_one(key) as u32))
                })
                .collect();
            // A clause is redundant if a strictly smaller clause is a subset of it.
            let absorbs = |clause_a_idx: usize, clause_b_idx: usize| {
                let clause_a = &combined_clauses[clause_a_idx];
                let clause_b = &combined_clauses[clause_b_idx];

                clause_a_idx != clause_b_idx
                    && clause_b.reconcilable
                    && !clause_b.wedge
                    && clause_b.possibilities.len() < clause_a.possibilities.len()
                    && variable_masks[clause_a_idx] & variable_masks[clause_b_idx] == variable_masks[clause_b_idx]
                    && clause_a.contains(clause_b)
            };

            let mut redundant_indices = vec![false; combined_clauses.len()];
            if combined_clauses.len() >= INDEXED_SATURATION_LENGTH {
                // A clause contains another only if it holds the other's first literal.
                let mut first_literal_clauses: HashMap<(Word, u64), Vec<usize>> = HashMap::default();
                let mut clauses_without_literal = Vec::new();
                for (clause_b_idx, clause_b) in combined_clauses.iter().enumerate() {
                    if !clause_b.reconcilable || clause_b.wedge {
                        continue;
                    }

                    match clause_b
                        .possibilities
                        .first()
                        .and_then(|(&variable, assertions)| assertions.keys().next().map(|&hash| (variable, hash)))
                    {
                        Some(literal) => first_literal_clauses.entry(literal).or_default().push(clause_b_idx),
                        None => clauses_without_literal.push(clause_b_idx),
                    }
                }

                let first_literal_clauses = &first_literal_clauses;
                for (clause_a_idx, clause_a) in combined_clauses.iter().enumerate() {
                    if clause_a.wedge {
                        continue;
                    }

                    redundant_indices[clause_a_idx] = clauses_without_literal
                        .iter()
                        .chain(clause_a.possibilities.iter().flat_map(|(&variable, assertions)| {
                            assertions
                                .keys()
                                .filter_map(move |&hash| first_literal_clauses.get(&(variable, hash)))
                                .flatten()
                        }))
                        .any(|&clause_b_idx| absorbs(clause_a_idx, clause_b_idx));
                }
            } else {
                for (clause_a_idx, clause_a) in combined_clauses.iter().enumerate() {
                    if !clause_a.wedge {
                        redundant_indices[clause_a_idx] =
                            (0..combined_clauses.len()).any(|clause_b_idx| absorbs(clause_a_idx, clause_b_idx));
                    }
                }
            }

            combined_clauses
                .into_iter()
                .zip(redundant_indices)
                .filter_map(|(clause, redundant)| (!redundant).then_some(clause))
                .collect()
        };

        // Consensus rule: remove redundant consensus clauses.
        // (A | X) & (!A | Y) implies (X | Y). If (X | Y) already exists, it is redundant.
        //
        // Fast path: when every clause has exactly one variable, the only way the rule
        // can fire is on a directly contradictory pair `(A)` and `(!A)`. Such a pair
        // would already have been resolved away during unit propagation above, so by
        // the time we reach here in the all-size-one case there is nothing left to do.
        let simplified_clauses_len = simplified_clauses.len();
        let all_simplified_size_one = all_combined_size_one
            && simplified_clauses.iter().all(|c| c.wedge || !c.reconcilable || c.possibilities.len() == 1);
        if !all_simplified_size_one && simplified_clauses_len > 2 && simplified_clauses_len < consensus_limit {
            let mut removed_hashes: HashSet<u32> = HashSet::default();
            let singleton_masks: Vec<u64> = simplified_clauses
                .iter()
                .map(|clause| {
                    clause
                        .possibilities
                        .iter()
                        .filter(|(_, assertions)| assertions.len() == 1)
                        .fold(0, |mask, (key, _)| mask | 1u64.rotate_left(hasher.hash_one(key) as u32))
                })
                .collect();

            for (clause_a_idx, clause_a) in simplified_clauses.iter().enumerate() {
                'pairs: for (clause_b_idx, clause_b) in simplified_clauses.iter().enumerate().skip(clause_a_idx + 1) {
                    if singleton_masks[clause_a_idx] & singleton_masks[clause_b_idx] == 0
                        || !clause_a.reconcilable
                        || clause_a.wedge
                        || !clause_b.reconcilable
                        || clause_b.wedge
                        || removed_hashes.contains(&clause_a.hash)
                        || removed_hashes.contains(&clause_b.hash)
                    {
                        continue;
                    }

                    let mut negated_key = None;
                    for (index, (&common_key, a_possibilities)) in clause_a.possibilities.iter().enumerate() {
                        if a_possibilities.len() != 1 {
                            continue;
                        }

                        let Some(b_possibilities) = clause_b
                            .possibilities
                            .get_index(index)
                            .filter(|(key, _)| **key == common_key)
                            .map(|(_, possibilities)| possibilities)
                            .or_else(|| clause_b.possibilities.get(&common_key))
                        else {
                            continue;
                        };

                        if b_possibilities.len() == 1
                            && a_possibilities
                                .values()
                                .next()
                                .is_some_and(|a| b_possibilities.values().next().is_some_and(|b| a.is_negation_of(b)))
                            && negated_key.replace(common_key).is_some()
                        {
                            continue 'pairs;
                        }
                    }

                    if let Some(negated_key) = negated_key {
                        let mut new_possibilities: AssertionMap<Word, AssertionMap<u64, Assertion>> =
                            AssertionMap::default();

                        for (var_id, possibilities) in &clause_a.possibilities {
                            if *var_id != negated_key {
                                new_possibilities
                                    .entry(*var_id)
                                    .or_default()
                                    .extend(possibilities.iter().map(|(&k, v)| (k, v.clone())));
                            }
                        }

                        for (var_id, possibilities) in &clause_b.possibilities {
                            if *var_id != negated_key {
                                new_possibilities
                                    .entry(*var_id)
                                    .or_default()
                                    .extend(possibilities.iter().map(|(&k, v)| (k, v.clone())));
                            }
                        }

                        let conflict_clause =
                            Clause::new(new_possibilities, clause_a.condition_span, clause_a.span, None, None, None);
                        removed_hashes.insert(conflict_clause.hash);
                    }
                }
            }

            simplified_clauses.retain(|f| !removed_hashes.contains(&f.hash));
        }

        (simplified_clauses, propagated_units)
    }

    let mut seen: HashSet<u32> = HashSet::default();
    let mut unique_clauses = clauses.into_iter().filter(|c| seen.insert(c.hash)).collect();

    loop {
        let (simplified, propagated_units) = saturate_clauses_inner(
            unique_clauses,
            thresholds.saturation_complexity.into(),
            thresholds.consensus_limit.into(),
        );

        if !propagated_units {
            return simplified;
        }

        unique_clauses = simplified;
    }
}

/// Extracts simple assertions from a set of clauses and identifies which are "active".
///
/// This function iterates through a set of clauses to pull out two kinds of information:
///
/// 1.  A collection of all simple assertions made about variables.
/// 2.  A subset of those assertions that are "active" based on a specific conditional context.
///
/// It also populates a given `HashSet` with all variable IDs referenced in the clauses.
///
/// Note: This function does not find a full satisfying assignment (a "model") in the
/// SAT-solver sense. It only extracts explicitly stated assertions where a clause concerns
/// a single variable (e.g., `$foo is TypeA | TypeB`).
///
/// # Arguments
///
/// * `clauses` - A slice of clauses to analyze.
/// * `creating_conditional_id` - An optional `Span` representing a conditional context.
///   An assertion is "active" if its clause is not generated and its `condition_span` matches this ID.
/// * `conditionally_referenced_var_ids` - A mutable `HashSet` that will be populated with all
///   variable IDs found in non-generated clauses.
///
/// # Returns
///
/// A tuple containing two maps:
///
/// 1. `SatisfyingAssignments`: Maps a variable ID to its list of possible
///    truth assignments. Each inner `Vec<Assertion>` represents a disjunction (OR).
/// 2. `ActiveTruths`: Maps a variable ID to a set of indices. These
///    indices point to the "active" assertions in the first map's `Vec`.
///
/// # Panics
///
/// Panics if a reconcilable clause with exactly one possibility has an empty possibilities map.
/// This should never happen with properly constructed clauses.
#[inline]
pub fn find_satisfying_assignments(
    clauses: &[Clause],
    creating_conditional_id: Option<Span>,
    conditionally_referenced_var_ids: &mut WordSet,
) -> (SatisfyingAssignments, ActiveTruths) {
    find_satisfying_assignments_iter(clauses, creating_conditional_id, conditionally_referenced_var_ids)
}

/// Extracts satisfying assignments from borrowed clauses without collecting them.
#[inline]
pub fn find_satisfying_assignments_iter<'clause>(
    clauses: impl IntoIterator<Item = &'clause Clause>,
    creating_conditional_id: Option<Span>,
    conditionally_referenced_var_ids: &mut WordSet,
) -> (SatisfyingAssignments, ActiveTruths) {
    let mut truths: AssertionMap<Word, AssertionSet> = AssertionMap::default();
    let mut active_truths: AssertionMap<Word, HashSet<usize>> = AssertionMap::default();

    for clause in clauses {
        // Populate referenced variables from all non-generated clauses.
        if !clause.generated {
            for var_id in clause.possibilities.keys() {
                // We only care about actual variables, not temporary expression placeholders.
                if !var_id.as_bytes().starts_with(b"*") {
                    conditionally_referenced_var_ids.insert(*var_id);
                }
            }
        }

        // A clause represents a "truth" if it's reconcilable and asserts a single fact
        // about a single variable. This is an oversimplification for `possible_types.len() > 1` cases
        // which represent ORs, but it's consistent with the original logic.
        if !clause.reconcilable || clause.possibilities.len() != 1 {
            continue;
        }

        // Extract the single variable and its possible assertions.
        let Some((variable_id, possible_types)) = clause.possibilities.iter().next() else {
            continue;
        };

        if variable_id.as_bytes().starts_with(b"*") {
            continue;
        }

        let assertions = possible_types.values().cloned().collect::<Vec<_>>();
        let truth_entry = truths.entry(*variable_id).or_default();
        let new_truth_index = truth_entry.len();
        truth_entry.push(assertions);

        if let Some(creating_conditional_id) = creating_conditional_id
            && creating_conditional_id == clause.condition_span
            && !clause.generated
        {
            active_truths.entry(*variable_id).or_default().insert(new_truth_index);
        }
    }

    (truths, active_truths)
}

/// Performs a logical OR (disjunction) on two sets of CNF clauses.
///
/// This function takes two formulas in Conjunctive Normal Form (CNF), `F1` and `F2`,
/// and computes `F1 ∨ F2`. The result is a new formula also in CNF.
///
/// ## Logic
///
/// The implementation uses the distributive property of logic:
/// `(A ∧ B) ∨ (C ∧ D) = (A ∨ C) ∧ (A ∨ D) ∧ (B ∨ C) ∧ (B ∨ D)`
///
/// This is achieved by computing the **Cartesian product** of the clauses from each set.
/// Each clause from `left_clauses` is merged with each clause from `right_clauses` to
/// form the new set of clauses.
///
/// During this process, any newly formed clause that is a **tautology** (e.g., contains
/// `A ∨ ¬A`) is discarded, as it is always true and thus redundant in a CNF formula.
///
/// # Arguments
///
/// * `left_clauses` - A `Vec<Clause>` representing the first CNF formula.
/// * `right_clauses` - A `Vec<Clause>` representing the second CNF formula.
/// * `conditional_object_id` - The `Span` to assign to the newly created clauses.
///
/// # Returns
///
/// A `Vec<Clause>` representing the resulting CNF formula.
#[inline]
#[must_use]
pub fn disjoin_clauses(
    left_clauses: Vec<Clause>,
    right_clauses: Vec<Clause>,
    conditional_object_id: Span,
    thresholds: &AlgebraThresholds,
) -> Vec<Clause> {
    let left_clauses_len = left_clauses.len();
    let right_clauses_len = right_clauses.len();

    if left_clauses_len == 0 {
        // If there are no left clauses, return the right ones.
        return right_clauses;
    }

    if right_clauses_len == 0 {
        // If there are no right clauses, return the left ones.
        return left_clauses;
    }

    if left_clauses_len > usize::from(thresholds.disjunction_complexity)
        || right_clauses_len > usize::from(thresholds.disjunction_complexity)
    {
        // If either side is too complex, bail out early.
        return vec![];
    }

    let Some((last_right_clause, other_right_clauses)) = right_clauses.split_last() else {
        return left_clauses;
    };

    let mut clauses = Vec::with_capacity(left_clauses_len.saturating_mul(right_clauses_len));

    // This is creating the cartesian product of two CNF formulas, which is correct for (F1 ∨ F2).
    // (A ∧ B) ∨ (C ∧ D) becomes (A ∨ C) ∧ (A ∨ D) ∧ (B ∨ C) ∧ (B ∨ D).
    for left_clause in left_clauses {
        for right_clause in other_right_clauses {
            clauses.extend(disjoin_clause(left_clause.clone(), right_clause, conditional_object_id));
        }

        clauses.extend(disjoin_clause(left_clause, last_right_clause, conditional_object_id));
    }

    clauses
}

/// The clause `left_clause ∨ right_clause`, or none when it always holds.
fn disjoin_clause(left_clause: Clause, right_clause: &Clause, conditional_object_id: Span) -> Option<Clause> {
    if left_clause.wedge {
        return (!right_clause.wedge).then(|| right_clause.clone());
    }

    if right_clause.wedge {
        return Some(left_clause);
    }

    let reconcilable = left_clause.reconcilable && right_clause.reconcilable;
    let mut possibilities = left_clause.possibilities;
    for (var, possible_types) in &right_clause.possibilities {
        match possibilities.get_mut(var) {
            Some(existing) => {
                existing.extend(possible_types.iter().map(|(&k, v)| (k, v.clone())));
            }
            None => {
                possibilities.insert(*var, possible_types.clone());
            }
        }
    }

    // If a combined clause contains `A` and `!A`, it's a tautology (always true)
    // and can be removed from a CNF formula.
    let is_tautology = possibilities.values().any(|var_possibilities| {
        var_possibilities.len() > 1
            && var_possibilities.iter().enumerate().any(|(index, (&hash, assertion))| {
                var_possibilities.get_full(&cached_negated_hash(hash, assertion)).is_some_and(
                    |(negation_index, _, negation)| negation_index > index && assertion.is_negation_of(negation),
                )
            })
    });

    (!is_tautology).then(|| {
        Clause::new(
            possibilities,
            conditional_object_id,
            conditional_object_id,
            Some(false),
            Some(reconcilable),
            Some(true),
        )
    })
}

/// Computes the logical negation of a formula in Conjunctive Normal Form (CNF).
///
/// This function takes a formula `F` and computes `¬F`. The negation of a CNF formula
/// is transformed back into a simplified CNF representation.
///
/// ## Logic
///
/// The logical negation of a CNF formula typically involves applying De Morgan's laws,
/// which results in a Disjunctive Normal Form (DNF). This function then converts the
/// resulting DNF back into a simplified CNF.
///
/// The implementation achieves this by:
/// 1.  Grouping the "impossibilities" from the input clauses, which is equivalent to
///     negating each literal.
/// 2.  Applying `saturate_clauses` to simplify the resulting set of clauses into a
///     final, normalized CNF.
///
/// If the negation results in a contradiction (e.g., negating a tautology), the function
/// returns a `wedge` clause, which represents a logically false state.
///
/// # Arguments
///
/// * `clauses` - A `Vec<Clause>` representing the CNF formula to be negated.
///
/// # Returns
///
/// A `Some(Vec<Clause>)` representing the negated and simplified CNF formula,
/// or `None` if the negation is not possible due to complexity or other constraints.
#[inline]
#[must_use]
pub fn negate_formula(clauses: &[Clause], thresholds: &AlgebraThresholds) -> Option<Vec<Clause>> {
    let clauses: Vec<&Clause> = clauses
        .iter()
        .filter(|clause| {
            clause.reconcilable
                && (clause.wedge
                    || clause.possibilities.values().all(|assertions| assertions.values().all(Assertion::is_negatable)))
        })
        .collect();

    if clauses.is_empty() {
        return Some(vec![]);
    }

    let impossible_clauses = group_impossibilities(clauses, thresholds.negation_complexity.into())?;
    if impossible_clauses.is_empty() {
        return Some(vec![]);
    }

    let negated = saturate_clauses(impossible_clauses.iter().as_slice(), thresholds);

    Some(negated)
}

#[inline]
fn group_impossibilities(mut clauses: Vec<&Clause>, max_complexity: usize) -> Option<Vec<Clause>> {
    let mut seed_clauses = Vec::new();
    let mut complexity = 1usize;

    let Some(clause) = clauses.pop() else {
        return Some(seed_clauses);
    };

    if !clause.wedge {
        for (var, possibility_map) in &clause.possibilities {
            for assertion in possibility_map.values() {
                let impossible_type = assertion.get_negation();
                let hash = impossible_type.to_hash();

                let mut seed_clause_possibilities = AssertionMap::default();
                seed_clause_possibilities.insert(*var, AssertionMap::from_iter([(hash, impossible_type)]));

                let seed_clause = Clause::new(
                    seed_clause_possibilities,
                    clause.condition_span,
                    clause.span,
                    None,
                    None,
                    Some(clause.generated),
                );

                seed_clauses.push(seed_clause);
            }
        }
    }

    if clauses.is_empty() || seed_clauses.is_empty() {
        return Some(seed_clauses);
    }

    let mut complexity_upper_bound = seed_clauses.len();
    for clause in &clauses {
        let possibilities_count: usize = clause.possibilities.values().map(AssertionMap::len).sum();

        complexity_upper_bound = complexity_upper_bound.saturating_mul(possibilities_count);

        if complexity_upper_bound > max_complexity {
            return None;
        }
    }

    while let Some(clause) = clauses.pop() {
        let mut new_clauses = Vec::with_capacity(seed_clauses.len() * 4);

        let clause_negations: Vec<(Word, Vec<(u64, Assertion)>)> = clause
            .possibilities
            .iter()
            .map(|(var, possibility_map)| {
                let negs = possibility_map
                    .values()
                    .map(|a| {
                        let neg = a.get_negation();
                        let hash = neg.to_hash();
                        (hash, neg)
                    })
                    .collect();

                (*var, negs)
            })
            .collect();

        for grouped_clause in &seed_clauses {
            for (var, negations) in &clause_negations {
                'next: for (impossible_hash, impossible_type) in negations {
                    complexity += 1;
                    if complexity > max_complexity {
                        return None;
                    }

                    if let Some(new_insert_value) = grouped_clause.possibilities.get(var) {
                        for (_, a) in new_insert_value {
                            if a.is_negation_of(impossible_type) {
                                break 'next;
                            }
                        }
                    }

                    let mut new_clause_possibilities = grouped_clause.possibilities.clone();

                    new_clause_possibilities
                        .entry(*var)
                        .or_insert_with(AssertionMap::default)
                        .insert(*impossible_hash, impossible_type.clone());

                    new_clauses.push(Clause::new(
                        new_clause_possibilities,
                        grouped_clause.condition_span,
                        clause.span,
                        Some(false),
                        Some(true),
                        Some(true),
                    ));
                }
            }
        }

        seed_clauses = new_clauses;
    }

    seed_clauses.reverse();

    Some(seed_clauses)
}

#[inline]
fn index_keys_match<T, U, V>(map1: &AssertionMap<T, U>, map2: &AssertionMap<T, V>) -> bool
where
    T: Eq + Ord + Hash,
{
    map1.len() == map2.len()
        && (map1.keys().eq(map2.keys()) || (map1.len() > 1 && map1.keys().all(|k| map2.contains_key(k))))
}

fn single_value(assertion: &Assertion) -> Option<&TAtomic> {
    match assertion {
        Assertion::IsIdentical(
            atomic @ (TAtomic::Scalar(
                TScalar::Integer(TInteger::Literal(_))
                | TScalar::String(TString { literal: Some(TStringLiteral::Value(_)), .. }),
            )
            | TAtomic::Object(TObject::Enum(TEnum { case: Some(_), .. }))),
        )
        | Assertion::IsType(atomic @ TAtomic::Object(TObject::Enum(TEnum { case: Some(_), .. }))) => Some(atomic),
        _ => None,
    }
}

const fn excludes_null(assertion: &Assertion) -> bool {
    matches!(
        assertion,
        Assertion::IsType(
            TAtomic::Scalar(_)
                | TAtomic::Array(_)
                | TAtomic::Object(_)
                | TAtomic::Iterable(_)
                | TAtomic::Callable(_)
                | TAtomic::Resource(_)
        )
    )
}

fn is_null_hash() -> u64 {
    thread_local! {
        static IS_NULL_HASH: u64 = Assertion::IsType(TAtomic::Null).to_hash();
    }

    IS_NULL_HASH.with(|hash| *hash)
}

fn cached_negated_hash(hash: u64, assertion: &Assertion) -> u64 {
    thread_local! {
        static NEGATED_HASHES: std::cell::RefCell<HashMap<u64, u64>> = std::cell::RefCell::new(HashMap::default());
    }

    NEGATED_HASHES.with(|cache| *cache.borrow_mut().entry(hash).or_insert_with(|| assertion.negated_hash()))
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use mago_codex::assertion::Assertion;
    use mago_span::Span;
    use mago_word::Word;
    use mago_word::WordSet;
    use mago_word::word;

    use super::ActiveTruths;
    use super::AlgebraThresholds;
    use super::SatisfyingAssignments;
    use super::disjoin_clauses;
    use super::find_satisfying_assignments;
    use super::saturate_clauses;
    use super::saturate_shared_clauses;
    use crate::AssertionMap;
    use crate::clause::Clause;

    fn clause(offset: u32, literals: &[(&str, Assertion)]) -> Clause {
        let mut possibilities: AssertionMap<Word, AssertionMap<u64, Assertion>> = AssertionMap::default();
        for (variable, assertion) in literals {
            possibilities.entry(word(variable)).or_default().insert(assertion.to_hash(), assertion.clone());
        }
        Clause::new(
            possibilities,
            Span::dummy(offset + 1000, offset + 1001),
            Span::dummy(offset, offset + 1),
            None,
            None,
            Some(offset % 2 == 1),
        )
    }

    #[test]
    fn clause_containment_matches_reordered_variables_and_assertions() {
        let container = clause(1, &[("$x", Assertion::Truthy), ("$x", Assertion::IsIsset), ("$y", Assertion::Falsy)]);
        let reordered = clause(2, &[("$y", Assertion::Falsy), ("$x", Assertion::IsIsset), ("$x", Assertion::Truthy)]);
        assert!(container.contains(&reordered));
        assert!(reordered.contains(&container));
        assert!(container.contains(&clause(3, &[("$y", Assertion::Falsy)])));
        assert!(!container.contains(&clause(4, &[("$y", Assertion::Truthy)])));
        assert!(!container.contains(&clause(5, &[("$z", Assertion::Falsy)])));
    }

    #[test]
    fn satisfying_assignments_keeps_the_slice_function_pointer_api() {
        type ExtractAssignments = for<'clauses, 'vars> fn(
            &'clauses [Clause],
            Option<Span>,
            &'vars mut WordSet,
        ) -> (SatisfyingAssignments, ActiveTruths);
        let extract: ExtractAssignments = find_satisfying_assignments;
        let clauses = [clause(2, &[("$x", Assertion::Truthy)]), clause(4, &[("$y", Assertion::Falsy)])];
        let mut referenced = WordSet::default();
        let (truths, active) = extract(&clauses, Some(clauses[0].condition_span), &mut referenced);

        assert_eq!(truths.get(&word("$x")), Some(&vec![vec![Assertion::Truthy]]));
        assert_eq!(truths.get(&word("$y")), Some(&vec![vec![Assertion::Falsy]]));
        assert_eq!(active.get(&word("$x")).map(|indices| indices.iter().copied().collect::<Vec<_>>()), Some(vec![0]));
        assert!(!active.contains_key(&word("$y")));
        assert_eq!(referenced, WordSet::from_iter([word("$x"), word("$y")]));
    }

    fn assert_exact(actual: &[Clause], expected: &[Clause]) {
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in actual.iter().zip(expected) {
            assert_eq!(
                (actual.hash, actual.condition_span, actual.span, actual.wedge, actual.reconcilable, actual.generated),
                (
                    expected.hash,
                    expected.condition_span,
                    expected.span,
                    expected.wedge,
                    expected.reconcilable,
                    expected.generated,
                )
            );
            assert_eq!(actual.possibilities.len(), expected.possibilities.len());
            for ((variable, assertions), (expected_variable, expected_assertions)) in
                actual.possibilities.iter().zip(&expected.possibilities)
            {
                assert_eq!(variable, expected_variable);
                assert_eq!(assertions.iter().collect::<Vec<_>>(), expected_assertions.iter().collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn saturation_preserves_first_hash_winner_and_unit_order() {
        let first = clause(1, &[("$x", Assertion::Truthy)]);
        let second = clause(2, &[("$y", Assertion::Falsy)]);
        let duplicate = clause(3, &[("$x", Assertion::Truthy)]);
        let mut collision = clause(4, &[("$other", Assertion::Falsy)]);
        collision.hash = first.hash;
        let input = [first.clone(), second.clone(), duplicate, collision];
        let thresholds = AlgebraThresholds { saturation_complexity: 2, ..AlgebraThresholds::default() };

        assert_exact(&saturate_clauses(&input, &thresholds), &[first, second]);
        assert!(saturate_clauses(&input, &AlgebraThresholds { saturation_complexity: 1, ..thresholds },).is_empty());
    }

    #[test]
    fn unit_propagation_preserves_derived_metadata_and_variable_order() {
        let unit = clause(1, &[("$x", Assertion::Truthy)]);
        let compound = clause(2, &[("$x", Assertion::Falsy), ("$z", Assertion::Truthy), ("$y", Assertion::Falsy)]);
        let derived = compound.remove_possibilities(word("$x"));
        let expected = std::iter::once(unit.clone()).chain(derived).collect::<Vec<_>>();

        assert_exact(&saturate_clauses(&[unit, compound], &AlgebraThresholds::default()), &expected);
    }

    #[test]
    fn unit_propagation_applies_all_units_to_a_disjunction() {
        let input = [
            clause(1, &[("$a", Assertion::Truthy), ("$b", Assertion::Truthy), ("$c", Assertion::Truthy)]),
            clause(2, &[("$a", Assertion::Falsy)]),
            clause(3, &[("$b", Assertion::Falsy)]),
        ];

        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let reordered = order.map(|index| input[index].clone());
            let output = saturate_clauses(&reordered, &AlgebraThresholds::default());
            let (truths, _) = find_satisfying_assignments(&output, None, &mut WordSet::default());

            assert_eq!(truths.get(&word("$a")), Some(&vec![vec![Assertion::Falsy]]));
            assert_eq!(truths.get(&word("$b")), Some(&vec![vec![Assertion::Falsy]]));
            assert_eq!(truths.get(&word("$c")), Some(&vec![vec![Assertion::Truthy]]));
        }
    }

    #[test]
    fn unit_propagation_applies_newly_derived_units() {
        let input = [
            clause(1, &[("$a", Assertion::Truthy)]),
            clause(2, &[("$a", Assertion::Falsy), ("$b", Assertion::Truthy)]),
            clause(3, &[("$b", Assertion::Falsy), ("$c", Assertion::Truthy)]),
        ];

        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let reordered = order.map(|index| input[index].clone());
            let output = saturate_clauses(&reordered, &AlgebraThresholds::default());
            let (truths, _) = find_satisfying_assignments(&output, None, &mut WordSet::default());

            for variable in ["$a", "$b", "$c"] {
                assert_eq!(truths.get(&word(variable)), Some(&vec![vec![Assertion::Truthy]]));
            }
        }
    }

    #[test]
    fn resolution_preserves_the_first_clause_metadata() {
        let first = clause(1, &[("$x", Assertion::Truthy), ("$y", Assertion::Truthy)]);
        let second = clause(2, &[("$x", Assertion::Falsy), ("$y", Assertion::Truthy)]);
        let expected = first.remove_possibilities(word("$x")).into_iter().collect::<Vec<_>>();

        assert_exact(&saturate_clauses(&[first, second], &AlgebraThresholds::default()), &expected);
    }

    #[test]
    fn resolution_matches_keys_in_different_orders() {
        let first = clause(1, &[("$x", Assertion::Truthy), ("$y", Assertion::Truthy), ("$y", Assertion::IsIsset)]);
        let second = clause(2, &[("$y", Assertion::IsIsset), ("$y", Assertion::Truthy), ("$x", Assertion::Falsy)]);
        let expected = first.remove_possibilities(word("$x")).into_iter().collect::<Vec<_>>();

        assert_exact(&saturate_clauses(&[first, second], &AlgebraThresholds::default()), &expected);
    }

    #[test]
    fn disjunction_keeps_common_implication_consequences() {
        let input = [
            clause(1, &[("$a", Assertion::Truthy), ("$b", Assertion::Truthy)]),
            clause(2, &[("$a", Assertion::Falsy), ("$value", Assertion::Truthy)]),
            clause(3, &[("$b", Assertion::Falsy), ("$value", Assertion::Truthy)]),
        ];
        let output = saturate_clauses(&input, &AlgebraThresholds::default());
        let (truths, _) = find_satisfying_assignments(&output, None, &mut WordSet::default());

        assert_eq!(truths.get(&word("$value")), Some(&vec![vec![Assertion::Truthy]]));
    }

    #[test]
    fn disjunction_does_not_infer_unshared_consequences() {
        let input = [
            clause(1, &[("$a", Assertion::Truthy), ("$b", Assertion::Truthy)]),
            clause(2, &[("$a", Assertion::Falsy), ("$left", Assertion::Truthy)]),
            clause(3, &[("$b", Assertion::Falsy), ("$right", Assertion::Truthy)]),
        ];
        let output = saturate_clauses(&input, &AlgebraThresholds::default());
        let (truths, _) = find_satisfying_assignments(&output, None, &mut WordSet::default());

        assert!(!truths.contains_key(&word("$left")));
        assert!(!truths.contains_key(&word("$right")));
    }

    #[test]
    fn common_consequences_respect_consensus_limit() {
        let input = [
            clause(1, &[("$a", Assertion::Truthy), ("$b", Assertion::Truthy)]),
            clause(2, &[("$a", Assertion::Falsy), ("$value", Assertion::Truthy)]),
            clause(3, &[("$b", Assertion::Falsy), ("$value", Assertion::Truthy)]),
        ];
        let thresholds = AlgebraThresholds { consensus_limit: 3, ..AlgebraThresholds::default() };
        let output = saturate_clauses(&input, &thresholds);
        let (truths, _) = find_satisfying_assignments(&output, None, &mut WordSet::default());

        assert!(!truths.contains_key(&word("$value")));
    }

    #[test]
    fn common_consequences_preserve_satisfying_assignments() {
        let variables = ["$a", "$b", "$value"].map(word);
        let evaluate = |clause: &Clause, assignment: usize| {
            clause.possibilities.iter().any(|(variable, assertions)| {
                variables.iter().position(|candidate| candidate == variable).is_some_and(|index| {
                    assertions
                        .values()
                        .any(|assertion| matches!(assertion, Assertion::Truthy) == (assignment & (1 << index) != 0))
                })
            })
        };

        for polarity in 0..8 {
            let assertions =
                [0, 1, 2].map(|index| if polarity & (1 << index) != 0 { Assertion::Truthy } else { Assertion::Falsy });
            let input = [
                clause(1, &[("$a", assertions[0].clone()), ("$b", assertions[1].clone())]),
                clause(2, &[("$a", assertions[0].get_negation()), ("$value", assertions[2].clone())]),
                clause(3, &[("$b", assertions[1].get_negation()), ("$value", assertions[2].clone())]),
            ];

            for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
                let reordered = order.map(|index| input[index].clone());
                let output = saturate_clauses(&reordered, &AlgebraThresholds::default());
                let (truths, _) = find_satisfying_assignments(&output, None, &mut WordSet::default());

                assert_eq!(truths.get(&word("$value")), Some(&vec![vec![assertions[2].clone()]]));
                for assignment in 0..8 {
                    if input.iter().all(|clause| evaluate(clause, assignment)) {
                        assert!(output.iter().all(|clause| evaluate(clause, assignment)));
                    }
                }
            }
        }
    }

    #[test]
    fn absorption_preserves_wedges_and_survivor_order() {
        let compound = clause(1, &[("$x", Assertion::Truthy), ("$y", Assertion::Truthy)]);
        let unit = clause(2, &[("$y", Assertion::Truthy)]);
        let wedge = Clause::new(
            compound.possibilities.clone(),
            Span::dummy(100, 101),
            Span::dummy(100, 101),
            Some(true),
            None,
            Some(true),
        );
        let unreconcilable = Clause::new(
            compound.possibilities.clone(),
            Span::dummy(200, 201),
            Span::dummy(200, 201),
            None,
            Some(false),
            None,
        );
        let expected = [unit.clone(), wedge.clone()];

        assert_exact(
            &saturate_clauses(&[compound, unit, wedge, unreconcilable], &AlgebraThresholds::default()),
            &expected,
        );
    }

    #[test]
    fn consensus_preserves_order_and_strict_limit() {
        let first = clause(1, &[("$x", Assertion::Truthy), ("$y", Assertion::Truthy)]);
        let second = clause(2, &[("$x", Assertion::Falsy), ("$z", Assertion::Truthy)]);
        let consensus = clause(3, &[("$y", Assertion::Truthy), ("$z", Assertion::Truthy)]);
        let input = [first.clone(), second.clone(), consensus];
        let thresholds = AlgebraThresholds { consensus_limit: 3, ..AlgebraThresholds::default() };

        assert_exact(&saturate_clauses(&input, &thresholds), &input);
        assert_exact(
            &saturate_clauses(&input, &AlgebraThresholds { consensus_limit: 4, ..thresholds }),
            &[first, second],
        );
    }

    #[test]
    fn consensus_matches_reordered_variable_keys() {
        let first = clause(1, &[("$x", Assertion::Truthy), ("$y", Assertion::Truthy)]);
        let second = clause(2, &[("$z", Assertion::Truthy), ("$x", Assertion::Falsy)]);
        let consensus = clause(3, &[("$y", Assertion::Truthy), ("$z", Assertion::Truthy)]);
        let expected = [first.clone(), second.clone()];

        assert_exact(&saturate_clauses(&[first, second, consensus], &AlgebraThresholds::default()), &expected);
    }

    #[test]
    fn consensus_preserves_hash_collision_removal() {
        let first = clause(1, &[("$x", Assertion::Truthy), ("$y", Assertion::Truthy)]);
        let second = clause(2, &[("$x", Assertion::Falsy), ("$z", Assertion::Truthy)]);
        let consensus = clause(3, &[("$y", Assertion::Truthy), ("$z", Assertion::Truthy)]);
        let mut collision = clause(4, &[("$p", Assertion::Falsy), ("$q", Assertion::Falsy)]);
        collision.hash = consensus.hash;
        let expected = [first.clone(), second.clone()];

        assert_exact(&saturate_clauses(&[first, second, collision], &AlgebraThresholds::default()), &expected);
    }

    #[test]
    fn consensus_keeps_a_clause_implied_only_by_a_double_clash() {
        let first = clause(1, &[("$x", Assertion::Truthy), ("$y", Assertion::Truthy), ("$p", Assertion::Truthy)]);
        let second = clause(2, &[("$x", Assertion::Falsy), ("$y", Assertion::Falsy), ("$q", Assertion::Truthy)]);
        let consensus = clause(3, &[("$p", Assertion::Truthy), ("$q", Assertion::Truthy)]);
        let expected = [first.clone(), second.clone(), consensus.clone()];

        assert_exact(&saturate_clauses(&[first, second, consensus], &AlgebraThresholds::default()), &expected);
    }

    #[test]
    fn consensus_does_not_remove_a_parent_of_a_removed_clause() {
        let first = clause(1, &[("$p", Assertion::Truthy), ("$v", Assertion::Truthy)]);
        let second = clause(2, &[("$v", Assertion::Falsy), ("$u", Assertion::Truthy)]);
        let third = clause(3, &[("$p", Assertion::Truthy), ("$u", Assertion::Truthy)]);
        let fourth = clause(4, &[("$u", Assertion::Falsy), ("$v", Assertion::Truthy)]);
        let input = [first, second, third, fourth];
        let output = saturate_clauses(&input, &AlgebraThresholds::default());

        assert_eq!(output.len(), 3);
    }

    #[test]
    fn shared_saturation_keeps_survivor_allocations_and_input_values() {
        let compound = Rc::new(clause(1, &[("$x", Assertion::Truthy), ("$y", Assertion::Truthy)]));
        let unit = Rc::new(clause(2, &[("$y", Assertion::Truthy)]));
        let input = [Rc::clone(&compound), Rc::clone(&unit)];
        let mut output = saturate_shared_clauses(input.iter().cloned(), &AlgebraThresholds::default());

        assert_eq!(output.len(), 1);
        assert!(Rc::ptr_eq(&output[0], &unit));
        assert_eq!(compound.possibilities.len(), 2);
        Rc::make_mut(&mut output[0]).generated = true;
        assert!(!unit.generated);
    }

    #[test]
    fn shared_saturation_derives_clauses_without_changing_sources() {
        let unit = Rc::new(clause(1, &[("$x", Assertion::Truthy)]));
        let compound = Rc::new(clause(2, &[("$x", Assertion::Falsy), ("$y", Assertion::Truthy)]));
        let Some(reduced) = compound.remove_possibilities(word("$x")) else {
            panic!("removing $x should leave $y");
        };
        let expected = [unit.as_ref().clone(), reduced];
        let output = saturate_shared_clauses([Rc::clone(&unit), Rc::clone(&compound)], &AlgebraThresholds::default());

        assert_exact(&output.iter().map(|clause| clause.as_ref().clone()).collect::<Vec<_>>(), &expected);
        assert!(Rc::ptr_eq(&output[0], &unit));
        assert!(!Rc::ptr_eq(&output[1], &compound));
        assert_eq!(compound.possibilities.len(), 2);
    }

    #[test]
    fn disjunction_drops_clauses_holding_an_assertion_and_its_negation() {
        let counts = (0..10).map(|count| ("$x", Assertion::HasExactCount(count))).collect::<Vec<_>>();
        let left = vec![clause(1, &counts), clause(3, &[("$y", Assertion::Truthy)])];
        let right = vec![
            clause(5, &[("$x", Assertion::DoesNotHaveExactCount(5))]),
            clause(7, &[("$x", Assertion::DoesNotHaveExactCount(10))]),
        ];
        let output = disjoin_clauses(left, right, Span::dummy(0, 1), &AlgebraThresholds::default());

        assert_eq!(output.len(), 3);
        assert!(output.iter().all(|clause| {
            clause.possibilities.get(&word("$x")).is_none_or(|assertions| {
                !assertions.contains_key(&Assertion::HasExactCount(5).to_hash())
                    || !assertions.contains_key(&Assertion::DoesNotHaveExactCount(5).to_hash())
            })
        }));
    }

    #[test]
    fn large_saturation_resolves_and_absorbs_like_small_saturation() {
        let pair = |count: usize, flag: Assertion| clause(1, &[("$x", Assertion::HasExactCount(count)), ("$p", flag)]);
        let interacting = [
            pair(100, Assertion::Truthy),
            pair(100, Assertion::Falsy),
            clause(1, &[("$y", Assertion::HasExactCount(7))]),
            clause(3, &[("$y", Assertion::HasExactCount(7)), ("$z", Assertion::Truthy)]),
        ];
        let filler = (0..40).map(|count| {
            clause(1, &[("$x", Assertion::HasExactCount(count)), ("$w", Assertion::HasExactCount(count))])
        });
        let thresholds = AlgebraThresholds::default();
        let small = saturate_clauses(&interacting, &thresholds);
        let large = saturate_clauses(&filler.chain(interacting.iter().cloned()).collect::<Vec<_>>(), &thresholds);

        let resolved = clause(1, &[("$x", Assertion::HasExactCount(100))]);
        for output in [&small, &large] {
            assert!(output.iter().any(|clause| clause.hash == resolved.hash));
            assert!(
                output.iter().all(|clause| clause.hash != interacting[0].hash && clause.hash != interacting[1].hash)
            );
            assert!(output.iter().all(|clause| clause.hash != interacting[3].hash));
        }

        assert_eq!(large.len(), small.len() + 40);
    }
}
