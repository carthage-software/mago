use std::borrow::Cow;
use std::ops::Deref;
use std::rc::Rc;

use foldhash::HashMap;
use foldhash::HashSet;
use foldhash::HashSetExt;
use mago_codex::assertion::Assertion;
use mago_word::Word;
use mago_word::WordSet;

use crate::AlgebraThresholds;
use crate::AssertionMap;
use crate::cached_negated_hash;
use crate::clause::Clause;
use crate::negate_formula;
use crate::saturate_shared_clauses;

const INDEXED_LENGTH: usize = 32;

type Clauses = Vec<Rc<Clause>>;

/// Clauses that saturation leaves as they are.
///
/// Once there are many of them, the clauses keep an index, so that saturating them with a few more clauses, or
/// checking a condition against them, only looks at the clauses involved.
#[derive(Debug, Clone, Default)]
pub struct SaturatedClauses {
    clauses: Vec<Rc<Clause>>,
    index: Option<ClauseIndex>,
}

/// The result of saturating clauses around saturated ones, which refers to those instead of copying them when the
/// saturation keeps every clause as it is.
#[derive(Debug, Default)]
pub struct ClausesAround<'clauses> {
    before: Clauses,
    saturated: Option<&'clauses SaturatedClauses>,
    after: Clauses,
}

#[derive(Debug, Clone, Default)]
struct ClauseIndex {
    hashes: HashSet<u32>,
    variables: WordSet,
    all_name_variables: bool,
    literals: Option<LiteralIndex>,
}

/// The literals of clauses that each name one variable and leave no unit to propagate.
#[derive(Debug, Clone, Default)]
struct LiteralIndex {
    positions: HashMap<u32, usize>,
    literals: HashSet<(Word, u64)>,
    negated_units: HashSet<(Word, u64)>,
    first_positions: HashMap<Word, usize>,
    positions_by_assertions: HashMap<(Word, u64), Vec<usize>>,
}

impl SaturatedClauses {
    /// Saturates these clauses together with `added`, which come after them.
    pub fn saturate_with(&mut self, added: impl IntoIterator<Item = Rc<Clause>>, thresholds: &AlgebraThresholds) {
        let added = added.into_iter().collect::<Vec<_>>();
        if let Some(index) = &mut self.index
            && let Some((_, added)) = index.admit(&[], &added, self.clauses.len(), thresholds)
        {
            for clause in added {
                index.insert(self.clauses.len(), &clause);
                self.clauses.push(clause);
            }

            return;
        }

        *self =
            Self::from(saturate_shared_clauses(std::mem::take(&mut self.clauses).into_iter().chain(added), thresholds));
    }

    /// Saturates `before`, these clauses and `after`, in that order.
    #[must_use]
    pub fn saturate_around(
        &self,
        before: &[Rc<Clause>],
        after: &[Rc<Clause>],
        thresholds: &AlgebraThresholds,
    ) -> ClausesAround<'_> {
        if let Some(index) = &self.index
            && let Some((before, after)) = index.admit(before, after, self.clauses.len(), thresholds)
        {
            return ClausesAround { before, saturated: Some(self), after };
        }

        ClausesAround {
            before: saturate_shared_clauses(before.iter().chain(&self.clauses).chain(after).cloned(), thresholds),
            saturated: None,
            after: Vec::new(),
        }
    }

    pub fn retain(&mut self, keep: impl FnMut(&Rc<Clause>) -> bool) {
        let length = self.clauses.len();
        self.clauses.retain(keep);
        if self.clauses.len() != length {
            *self = Self::from(std::mem::take(&mut self.clauses));
        }
    }

    /// Whether these are the given clauses, in the same order.
    #[must_use]
    pub fn is(&self, clauses: &[Rc<Clause>]) -> bool {
        self.clauses.len() == clauses.len()
            && self.clauses.iter().zip(clauses).all(|(own, other)| Rc::ptr_eq(own, other))
    }

    #[must_use]
    pub fn hashes(&self) -> Cow<'_, HashSet<u32>> {
        match &self.index {
            Some(index) => Cow::Borrowed(&index.hashes),
            None => Cow::Owned(self.clauses.iter().map(|clause| clause.hash).collect()),
        }
    }

    #[must_use]
    pub fn variables(&self) -> Cow<'_, WordSet> {
        match &self.index {
            Some(index) => Cow::Borrowed(&index.variables),
            None => Cow::Owned(self.clauses.iter().flat_map(|clause| clause.possibilities.keys().copied()).collect()),
        }
    }

    /// The clauses that tell whether `formula` repeats or contradicts these clauses, in order: those with the hash of
    /// a clause of `formula`, the first that only names variables of `formula`, and those that imply a clause of its
    /// negation.
    #[must_use]
    pub fn relevant_to(&self, formula: &[Clause], thresholds: &AlgebraThresholds) -> Cow<'_, [Rc<Clause>]> {
        let Some(ClauseIndex { literals: Some(literals), .. }) = &self.index else {
            return Cow::Borrowed(&self.clauses);
        };

        let mut relevant =
            formula.iter().filter_map(|clause| literals.positions.get(&clause.hash).copied()).collect::<Vec<_>>();
        if let Some(first_position) = formula
            .iter()
            .flat_map(|clause| clause.possibilities.keys())
            .filter_map(|variable| literals.first_positions.get(variable).copied())
            .min()
        {
            relevant.push(first_position);
            for negated_clause in negate_formula(formula, thresholds).iter().flatten() {
                for (variable, assertions) in &negated_clause.possibilities {
                    let Some(found) = literals.positions_by_assertions.get(&(*variable, fingerprint(assertions)))
                    else {
                        continue;
                    };

                    relevant.extend(
                        found
                            .iter()
                            .copied()
                            .filter(|&position| self.clauses[position].possibilities.get(variable) == Some(assertions)),
                    );
                }
            }
        }

        relevant.sort_unstable();
        relevant.dedup();

        Cow::Owned(relevant.into_iter().map(|position| Rc::clone(&self.clauses[position])).collect())
    }
}

impl ClausesAround<'_> {
    /// The clauses, except those of the saturated clauses that the saturation kept.
    pub fn added(&self) -> impl Iterator<Item = &Rc<Clause>> {
        self.before.iter().chain(&self.after)
    }

    pub fn retain(&mut self, keep: impl FnMut(&Rc<Clause>) -> bool) {
        let mut clauses = std::mem::take(self).into_vec();
        clauses.retain(keep);
        self.before = clauses;
    }

    /// The clauses that assert nothing of these variables, nor compare with them.
    #[must_use]
    pub fn without_mentions_of(self, variables: &WordSet) -> Clauses {
        if variables.is_empty() {
            return self.into_vec();
        }

        let unmentioned = |clause: &Rc<Clause>| !clause.mentions_any(variables);
        match self.saturated {
            Some(saturated)
                if saturated.index.as_ref().is_some_and(|index| {
                    index.all_name_variables && index.variables.iter().all(|variable| variables.contains(variable))
                }) =>
            {
                self.before.into_iter().chain(self.after).filter(unmentioned).collect()
            }
            _ => {
                let mut clauses = self.into_vec();
                clauses.retain(unmentioned);
                clauses
            }
        }
    }

    #[must_use]
    pub fn into_vec(self) -> Clauses {
        match self.saturated {
            Some(saturated) => {
                self.before.into_iter().chain(saturated.clauses.iter().cloned()).chain(self.after).collect()
            }
            None => self.before,
        }
    }
}

impl From<Vec<Rc<Clause>>> for SaturatedClauses {
    fn from(clauses: Vec<Rc<Clause>>) -> Self {
        let index = (clauses.len() >= INDEXED_LENGTH).then(|| ClauseIndex::new(&clauses));

        Self { clauses, index }
    }
}

impl Deref for SaturatedClauses {
    type Target = [Rc<Clause>];

    fn deref(&self) -> &[Rc<Clause>] {
        &self.clauses
    }
}

impl ClauseIndex {
    fn new(clauses: &[Rc<Clause>]) -> Self {
        let mut index = Self {
            hashes: HashSet::with_capacity(clauses.len()),
            variables: WordSet::default(),
            all_name_variables: true,
            literals: clauses.iter().all(|clause| names_one_variable(clause)).then(LiteralIndex::default),
        };

        for (position, clause) in clauses.iter().enumerate() {
            index.insert(position, clause);
        }

        if let Some(literals) = &index.literals
            && literals.negated_units.iter().any(|literal| literals.literals.contains(literal))
        {
            index.literals = None;
        }

        index
    }

    fn insert(&mut self, position: usize, clause: &Clause) {
        self.variables.extend(clause.possibilities.keys().copied());
        self.all_name_variables &= !clause.wedge && !clause.possibilities.is_empty();
        if !self.hashes.insert(clause.hash) {
            self.literals = None;
        }

        let Some(literals) = &mut self.literals else {
            return;
        };

        literals.positions.insert(clause.hash, position);
        let Some((variable, assertions)) = reconcilable_literals(clause) else {
            return;
        };

        literals.first_positions.entry(variable).or_insert(position);
        literals.positions_by_assertions.entry((variable, fingerprint(assertions))).or_default().push(position);
        literals.literals.extend(assertions.keys().map(|&hash| (variable, hash)));
        match negated_unit_hash(assertions) {
            Some(negated_hash) if assertions.contains_key(&negated_hash) => self.literals = None,
            Some(negated_hash) => {
                literals.negated_units.insert((variable, negated_hash));
            }
            None => {}
        }
    }

    /// The clauses of `before` and `after` that saturating them around the indexed clauses keeps, when it keeps every
    /// clause as it is.
    fn admit(
        &self,
        before: &[Rc<Clause>],
        after: &[Rc<Clause>],
        length: usize,
        thresholds: &AlgebraThresholds,
    ) -> Option<(Clauses, Clauses)> {
        let indexed = self.literals.as_ref()?;
        let mut hashes = HashSet::default();
        let mut kept_before = Vec::with_capacity(before.len());
        for clause in before {
            if self.hashes.contains(&clause.hash) {
                return None;
            }

            if hashes.insert(clause.hash) {
                kept_before.push(Rc::clone(clause));
            }
        }

        let mut kept_after = Vec::with_capacity(after.len());
        for clause in after {
            if !self.hashes.contains(&clause.hash) && hashes.insert(clause.hash) {
                kept_after.push(Rc::clone(clause));
            }
        }

        if length + kept_before.len() + kept_after.len() > usize::from(thresholds.saturation_complexity) {
            return None;
        }

        let mut literals = HashSet::default();
        let mut negated_units = Vec::new();
        for clause in kept_before.iter().chain(&kept_after) {
            if !names_one_variable(clause) {
                return None;
            }

            let Some((variable, assertions)) = reconcilable_literals(clause) else {
                continue;
            };

            for &hash in assertions.keys() {
                if indexed.negated_units.contains(&(variable, hash)) {
                    return None;
                }

                literals.insert((variable, hash));
            }

            if let Some(negated_hash) = negated_unit_hash(assertions) {
                negated_units.push((variable, negated_hash));
            }
        }

        negated_units
            .iter()
            .all(|literal| !literals.contains(literal) && !indexed.literals.contains(literal))
            .then_some((kept_before, kept_after))
    }
}

fn names_one_variable(clause: &Clause) -> bool {
    clause.wedge || !clause.reconcilable || clause.possibilities.len() == 1
}

fn reconcilable_literals(clause: &Clause) -> Option<(Word, &AssertionMap<u64, Assertion>)> {
    if clause.wedge || !clause.reconcilable {
        return None;
    }

    clause.possibilities.first().map(|(&variable, assertions)| (variable, assertions))
}

fn negated_unit_hash(assertions: &AssertionMap<u64, Assertion>) -> Option<u64> {
    let (&hash, assertion) = assertions.first().filter(|_| assertions.len() == 1)?;

    Some(cached_negated_hash(hash, assertion))
}

fn fingerprint(assertions: &AssertionMap<u64, Assertion>) -> u64 {
    assertions.keys().fold(assertions.len() as u64, |fingerprint, hash| fingerprint ^ hash)
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use mago_codex::assertion::Assertion;
    use mago_span::Span;
    use mago_word::WordSet;
    use mago_word::word;

    use super::SaturatedClauses;
    use crate::AlgebraThresholds;
    use crate::AssertionMap;
    use crate::clause::Clause;
    use crate::saturate_shared_clauses;

    fn clause(literals: &[(&str, Assertion)], wedge: bool) -> Rc<Clause> {
        let mut possibilities = AssertionMap::default();
        for (variable, assertion) in literals {
            possibilities
                .entry(word(variable))
                .or_insert_with(AssertionMap::default)
                .insert(assertion.to_hash(), assertion.clone());
        }

        Rc::new(Clause::new(possibilities, Span::dummy(0, 1), Span::dummy(0, 1), Some(wedge), None, None))
    }

    fn next(state: &mut u64, bound: u64) -> u64 {
        *state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);

        (*state >> 33) % bound
    }

    fn random_clauses(state: &mut u64) -> Vec<Rc<Clause>> {
        let clause_count = usize::try_from(next(state, 3)).unwrap_or_default();
        std::iter::repeat_with(|| {
            let literal_count = usize::try_from(next(state, 2)).unwrap_or_default() + 1;
            let literals = std::iter::repeat_with(|| {
                let variable = ["$x", "$x", "$y"][usize::try_from(next(state, 3)).unwrap_or_default()];
                let count = usize::try_from(next(state, 50)).unwrap_or_default();
                let assertion = match next(state, 6) {
                    0 | 1 => Assertion::HasExactCount(count),
                    2 => Assertion::DoesNotHaveExactCount(count),
                    3 => Assertion::Truthy,
                    4 => Assertion::Falsy,
                    _ => Assertion::Any,
                };

                (variable, assertion)
            })
            .take(literal_count)
            .collect::<Vec<_>>();

            clause(&literals, next(state, 10) == 0)
        })
        .take(clause_count)
        .collect()
    }

    fn assert_same(actual: &[Rc<Clause>], expected: &[Rc<Clause>]) {
        assert_eq!(actual.len(), expected.len());
        assert!(actual.iter().zip(expected).all(|(actual, expected)| actual.hash == expected.hash));
    }

    #[test]
    fn indexed_saturation_matches_full_saturation() {
        let thresholds = AlgebraThresholds::default();
        let base = (0..40).map(|count| clause(&[("$x", Assertion::HasExactCount(count))], false)).collect::<Vec<_>>();
        let mut state = 7;
        let mut admitted = 0;

        for _ in 0..1_000 {
            let before = random_clauses(&mut state);
            let after = random_clauses(&mut state);
            let saturated = SaturatedClauses::from(base.clone());
            if saturated
                .index
                .as_ref()
                .and_then(|index| index.admit(&before, &after, base.len(), &thresholds))
                .is_some()
            {
                admitted += 1;
            }

            let expected = saturate_shared_clauses(before.iter().chain(&base).chain(&after).cloned(), &thresholds);
            assert_same(&saturated.saturate_around(&before, &after, &thresholds).into_vec(), &expected);

            let variables = match next(&mut state, 4) {
                0 => WordSet::default(),
                1 => WordSet::from_iter([word("$x")]),
                2 => WordSet::from_iter([word("$y")]),
                _ => WordSet::from_iter([word("$x"), word("$y")]),
            };
            let mut unmentioned = expected;
            unmentioned.retain(|clause| !clause.mentions_any(&variables));
            assert_same(
                &saturated.saturate_around(&before, &after, &thresholds).without_mentions_of(&variables),
                &unmentioned,
            );

            let mut extended = saturated;
            extended.saturate_with(after.iter().cloned(), &thresholds);
            let expected = saturate_shared_clauses(base.iter().chain(&after).cloned(), &thresholds);
            assert_same(&extended, &expected);

            extended.saturate_with(before.iter().cloned(), &thresholds);
            let expected = saturate_shared_clauses(expected.iter().chain(&before).cloned(), &thresholds);
            assert_same(&extended, &expected);
        }

        assert!((200..800).contains(&admitted));
    }

    #[test]
    fn is_compares_the_clauses_themselves() {
        let clauses = (0..3).map(|count| clause(&[("$x", Assertion::HasExactCount(count))], false)).collect::<Vec<_>>();
        let saturated = SaturatedClauses::from(clauses.clone());
        let equal_copy = clause(&[("$x", Assertion::HasExactCount(0))], false);

        assert!(saturated.is(&clauses));
        assert!(!saturated.is(&clauses[1..]));
        assert!(!saturated.is(&[equal_copy, Rc::clone(&clauses[1]), Rc::clone(&clauses[2])]));
    }
}
