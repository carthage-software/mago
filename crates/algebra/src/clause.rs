use std::collections::BTreeMap;
use std::hash::BuildHasher;
use std::hash::Hash;
use std::hash::Hasher;
use std::num::Wrapping;

use foldhash::fast::FixedState;

use mago_codex::assertion::Assertion;
use mago_codex::ttype::TType;
use mago_span::Span;
use mago_word::Word;
use mago_word::WordSet;
use mago_word::concat_word;
use mago_word::empty_word;
use mago_word::word;

use crate::AssertionMap;

#[derive(Clone, Debug, Eq)]
pub struct Clause {
    pub condition_span: Span,
    pub span: Span,
    pub hash: u32,
    pub possibilities: AssertionMap<Word, AssertionMap<u64, Assertion>>,
    pub wedge: bool,
    pub reconcilable: bool,
    pub generated: bool,
}

impl PartialEq for Clause {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash
    }
}

impl Hash for Clause {
    #[inline]
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        self.hash.hash(state);
    }
}

impl Clause {
    #[inline]
    #[must_use]
    pub fn new(
        possibilities: AssertionMap<Word, AssertionMap<u64, Assertion>>,
        condition_span: Span,
        span: Span,
        wedge: Option<bool>,
        reconcilable: Option<bool>,
        generated: Option<bool>,
    ) -> Clause {
        Clause {
            condition_span,
            span,
            wedge: wedge.unwrap_or(false),
            reconcilable: reconcilable.unwrap_or(true),
            generated: generated.unwrap_or(false),
            hash: get_hash(&possibilities, span, wedge.unwrap_or(false), reconcilable.unwrap_or(true)),
            possibilities,
        }
    }

    #[inline]
    #[must_use]
    pub fn remove_possibilities(&self, var_id: Word) -> Option<Clause> {
        let possibilities: AssertionMap<_, _> = self
            .possibilities
            .iter()
            .filter(|(key, _)| **key != var_id)
            .map(|(&key, assertions)| (key, assertions.clone()))
            .collect();

        if possibilities.is_empty() {
            return None;
        }

        Some(Clause::new(
            possibilities,
            self.condition_span,
            self.span,
            Some(self.wedge),
            Some(self.reconcilable),
            Some(self.generated),
        ))
    }

    #[inline]
    #[must_use]
    pub fn add_possibility(&self, var_id: Word, new_possibility: AssertionMap<u64, Assertion>) -> Clause {
        let mut replacement = Some(new_possibility);
        let mut possibilities: AssertionMap<_, _> = self
            .possibilities
            .iter()
            .map(|(&key, assertions)| {
                let assertions = if key == var_id {
                    replacement.take().unwrap_or_else(|| assertions.clone())
                } else {
                    assertions.clone()
                };
                (key, assertions)
            })
            .collect();
        if let Some(replacement) = replacement {
            possibilities.insert(var_id, replacement);
        }

        Clause::new(
            possibilities,
            self.condition_span,
            self.span,
            Some(self.wedge),
            Some(self.reconcilable),
            Some(self.generated),
        )
    }

    #[inline]
    #[must_use]
    pub fn contains(&self, other_clause: &Self) -> bool {
        if other_clause.possibilities.len() > self.possibilities.len() {
            return false;
        }

        other_clause.possibilities.iter().enumerate().all(|(index, (var, possible_types))| {
            self.possibilities
                .get_index(index)
                .filter(|(key, _)| *key == var)
                .map(|(_, possibilities)| possibilities)
                .or_else(|| self.possibilities.get(var))
                .is_some_and(|local_possibilities| {
                    possible_types.keys().enumerate().all(|(index, key)| {
                        local_possibilities.get_index(index).is_some_and(|(local_key, _)| local_key == key)
                            || local_possibilities.contains_key(key)
                    })
                })
        })
    }

    /// Whether the clause asserts something of one of these variables, or compares with one of them.
    #[inline]
    #[must_use]
    pub fn mentions_any(&self, variables: &WordSet) -> bool {
        !self.wedge
            && self.possibilities.iter().any(|(variable, assertions)| {
                variables.contains(variable)
                    || assertions.values().any(|assertion| {
                        assertion.referenced_variable().is_some_and(|referenced| variables.contains(&referenced))
                    })
            })
    }

    #[inline]
    #[must_use]
    pub fn get_impossibilities(&self) -> BTreeMap<Word, Vec<Assertion>> {
        self.possibilities
            .iter()
            .filter_map(|(variable, possibility)| {
                let negations: Vec<Assertion> = possibility.values().map(Assertion::get_negation).collect();

                if negations.is_empty() { None } else { Some((*variable, negations)) }
            })
            .collect()
    }

    #[inline]
    #[must_use]
    pub fn to_atom(&self) -> Word {
        if self.possibilities.is_empty() {
            return word("<empty>");
        }

        let mut final_result = empty_word();
        let mut is_first_clause = true;

        for (var_id, values) in &self.possibilities {
            if !is_first_clause {
                final_result = concat_word!(final_result, " && ");
            }

            is_first_clause = false;

            let var_name = if var_id.as_bytes().starts_with(b"*") { word(b"<expr>") } else { *var_id };

            let mut clause_result = empty_word();
            let mut is_first_part_in_clause = true;
            for (_, value) in values {
                if !is_first_part_in_clause {
                    clause_result = concat_word!(clause_result, " || ");
                }
                is_first_part_in_clause = false;

                let part_atom = match value {
                    Assertion::Any => concat_word!(var_name, " is any"),
                    Assertion::Falsy => concat_word!("!", var_name),
                    Assertion::Truthy => var_name,
                    Assertion::IsType(v) | Assertion::IsIdentical(v) => {
                        concat_word!(var_name, " is ", v.get_id())
                    }
                    Assertion::IsNotType(v) | Assertion::IsNotIdentical(v) => {
                        concat_word!(var_name, " is not ", v.get_id())
                    }
                    _ => value.to_atom(),
                };

                clause_result = concat_word!(clause_result, part_atom);
            }

            if values.len() > 1 {
                clause_result = concat_word!("(", clause_result, ")");
            }

            final_result = concat_word!(final_result, clause_result);
        }

        final_result
    }
}

#[inline]
fn get_hash(
    possibilities: &AssertionMap<Word, AssertionMap<u64, Assertion>>,
    clause_span: Span,
    wedge: bool,
    reconcilable: bool,
) -> u32 {
    if wedge || !reconcilable {
        (Wrapping(clause_span.start.offset)
            + Wrapping(clause_span.end.offset)
            + Wrapping(if wedge { 100_000 } else { 0 }))
        .0
    } else {
        let mut hasher = FixedState::default().build_hasher();
        for possibility in possibilities {
            possibility.0.hash(&mut hasher);
            0.hash(&mut hasher);

            for i in possibility.1.keys() {
                i.hash(&mut hasher);
                1.hash(&mut hasher);
            }
        }

        hasher.finish() as u32
    }
}

impl std::fmt::Display for Clause {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_atom())
    }
}
