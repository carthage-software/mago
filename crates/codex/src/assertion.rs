use std::borrow::Cow;
use std::hash::BuildHasher;
use std::hash::Hash;

use foldhash::fast::FixedState;

use mago_word::Word;
use mago_word::concat_word;
use mago_word::i64_word;
use mago_word::usize_word;
use mago_word::word;

use crate::metadata::CodebaseMetadata;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::key::ArrayKey;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Assertion {
    Any,
    IsType(TAtomic),
    IsNotType(TAtomic),
    /// `is_subclass_of()` with a known class: narrows like `IsType`, but its negation removes only
    /// strict subclasses, since the class itself is not its own subclass.
    IsStrictSubclassOf(TAtomic),
    IsNotStrictSubclassOf(TAtomic),
    Falsy,
    Truthy,
    IsIdentical(TAtomic),
    IsNotIdentical(TAtomic),
    IsEqual(TAtomic),
    IsNotEqual(TAtomic),
    IsEqualIsset,
    IsIsset,
    IsNotIsset,
    HasStringArrayAccess,
    HasIntOrStringArrayAccess,
    ArrayKeyExists,
    ArrayKeyDoesNotExist,
    InArray(TUnion),
    NotInArray(TUnion),
    HasArrayKey(ArrayKey),
    DoesNotHaveArrayKey(ArrayKey),
    HasNonnullEntryForKey(ArrayKey),
    DoesNotHaveNonnullEntryForKey(ArrayKey),
    Empty,
    NonEmpty,
    NonEmptyCountable(bool),
    EmptyCountable,
    HasExactCount(usize),
    HasAtLeastCount(usize),
    DoesNotHaveExactCount(usize),
    DoesNotHasAtLeastCount(usize),
    IsLessThan(i64),
    IsLessThanOrEqual(i64),
    IsGreaterThan(i64),
    IsGreaterThanOrEqual(i64),
    /// A range fact implied by a comparison with a non-literal bound.
    ///
    /// For example, `$a > $b` with `int<0, max> $b` implies `$a > 0`
    /// in the true branch, but its negation does not imply `$a <= 0`.
    /// These assertions therefore deliberately negate to `Any`.
    IsLessThanFromBound(i64),
    IsLessThanOrEqualFromBound(i64),
    IsGreaterThanFromBound(i64),
    IsGreaterThanOrEqualFromBound(i64),
    /// An exact comparison with another tracked expression.
    ///
    /// Unlike bound-derived facts, these retain the relationship so consumers
    /// can reason about arithmetic such as `$limit - $length` after
    /// `$length < $limit`.
    IsLessThanVariable(Word),
    IsLessThanOrEqualVariable(Word),
    IsGreaterThanVariable(Word),
    IsGreaterThanOrEqualVariable(Word),
    StringLengthLessThan(i64),
    StringLengthGreaterThanOrEqual(i64),
    Countable,
    NotCountable(bool),
}

impl Assertion {
    #[must_use]
    pub fn to_atom(&self) -> Word {
        match self {
            Assertion::Any => word("any"),
            Assertion::Falsy => word("falsy"),
            Assertion::Truthy => word("truthy"),
            Assertion::IsEqualIsset => word("=isset"),
            Assertion::IsIsset => word("isset"),
            Assertion::IsNotIsset => word("!isset"),
            Assertion::HasStringArrayAccess => word("=string-array-access"),
            Assertion::HasIntOrStringArrayAccess => word("=int-or-string-array-access"),
            Assertion::ArrayKeyExists => word("array-key-exists"),
            Assertion::ArrayKeyDoesNotExist => word("!array-key-exists"),
            Assertion::EmptyCountable => word("empty-countable"),
            Assertion::Empty => word("empty"),
            Assertion::NonEmpty => word("non-empty"),
            Assertion::Countable => word("countable"),
            Assertion::NotCountable(_) => word("!countable"),
            Assertion::IsType(atomic) => atomic.get_id(),
            Assertion::IsNotType(atomic) => concat_word!(b"!", atomic.get_id()),
            Assertion::IsStrictSubclassOf(atomic) => concat_word!(b"subclass-of-", atomic.get_id()),
            Assertion::IsNotStrictSubclassOf(atomic) => concat_word!(b"!subclass-of-", atomic.get_id()),
            Assertion::IsIdentical(atomic) => concat_word!(b"=", atomic.get_id()),
            Assertion::IsNotIdentical(atomic) => concat_word!(b"!=", atomic.get_id()),
            Assertion::IsEqual(atomic) => concat_word!(b"~", atomic.get_id()),
            Assertion::IsNotEqual(atomic) => concat_word!(b"!~", atomic.get_id()),
            Assertion::InArray(union) => concat_word!(b"=in-array-", union.get_id()),
            Assertion::NotInArray(union) => concat_word!(b"!=in-array-", union.get_id()),
            Assertion::HasArrayKey(key) => concat_word!(b"=has-array-key-", key.to_atom()),
            Assertion::DoesNotHaveArrayKey(key) => concat_word!(b"!=has-array-key-", key.to_atom()),
            Assertion::HasNonnullEntryForKey(key) => concat_word!(b"=has-nonnull-entry-for-", key.to_atom()),
            Assertion::DoesNotHaveNonnullEntryForKey(key) => {
                concat_word!(b"!=has-nonnull-entry-for-", key.to_atom())
            }
            Assertion::HasExactCount(number) => concat_word!(b"has-exactly-", usize_word(*number)),
            Assertion::HasAtLeastCount(number) => concat_word!(b"has-at-least-", usize_word(*number)),
            Assertion::DoesNotHaveExactCount(number) => concat_word!(b"!has-exactly-", usize_word(*number)),
            Assertion::DoesNotHasAtLeastCount(number) => concat_word!(b"has-at-most-", usize_word(*number)),
            Assertion::IsLessThan(number) => concat_word!(b"is-less-than-", i64_word(*number)),
            Assertion::IsLessThanOrEqual(number) => concat_word!(b"is-less-than-or-equal-", i64_word(*number)),
            Assertion::IsGreaterThan(number) => concat_word!(b"is-greater-than-", i64_word(*number)),
            Assertion::IsGreaterThanOrEqual(number) => concat_word!(b"is-greater-than-or-equal-", i64_word(*number)),
            Assertion::IsLessThanFromBound(number) => concat_word!(b"is-less-than-from-bound-", i64_word(*number)),
            Assertion::IsLessThanOrEqualFromBound(number) => {
                concat_word!(b"is-less-than-or-equal-from-bound-", i64_word(*number))
            }
            Assertion::IsGreaterThanFromBound(number) => {
                concat_word!(b"is-greater-than-from-bound-", i64_word(*number))
            }
            Assertion::IsGreaterThanOrEqualFromBound(number) => {
                concat_word!(b"is-greater-than-or-equal-from-bound-", i64_word(*number))
            }
            Assertion::IsLessThanVariable(variable) => concat_word!(b"is-less-than-variable-", variable),
            Assertion::IsLessThanOrEqualVariable(variable) => {
                concat_word!(b"is-less-than-or-equal-variable-", variable)
            }
            Assertion::IsGreaterThanVariable(variable) => {
                concat_word!(b"is-greater-than-variable-", variable)
            }
            Assertion::IsGreaterThanOrEqualVariable(variable) => {
                concat_word!(b"is-greater-than-or-equal-variable-", variable)
            }
            Assertion::StringLengthLessThan(number) => {
                concat_word!(b"string-length-is-less-than-", i64_word(*number))
            }
            Assertion::StringLengthGreaterThanOrEqual(number) => {
                concat_word!(b"string-length-is-greater-than-or-equal-", i64_word(*number))
            }
            Assertion::NonEmptyCountable(negatable) => {
                if *negatable {
                    word("non-empty-countable")
                } else {
                    word("=non-empty-countable")
                }
            }
        }
    }

    #[must_use]
    pub fn to_hash(&self) -> u64 {
        FixedState::default().hash_one(self.to_atom())
    }

    /// Hash the opposite assertion without copying its type.
    #[must_use]
    pub fn negated_hash(&self) -> u64 {
        let atom = match self {
            Self::IsType(atomic) => concat_word!(b"!", atomic.get_id()),
            Self::IsNotType(atomic) => atomic.get_id(),
            Self::IsIdentical(atomic) => concat_word!(b"!=", atomic.get_id()),
            Self::IsNotIdentical(atomic) => concat_word!(b"=", atomic.get_id()),
            Self::IsEqual(atomic) => concat_word!(b"!~", atomic.get_id()),
            Self::IsNotEqual(atomic) => concat_word!(b"~", atomic.get_id()),
            Self::InArray(union) => concat_word!(b"!=in-array-", union.get_id()),
            Self::NotInArray(union) => concat_word!(b"=in-array-", union.get_id()),
            _ => self.get_negation().to_atom(),
        };

        FixedState::default().hash_one(atom)
    }

    #[must_use]
    pub fn is_negation(&self) -> bool {
        matches!(
            self,
            Assertion::Falsy
                | Assertion::IsNotType(_)
                | Assertion::IsNotStrictSubclassOf(_)
                | Assertion::IsNotEqual(_)
                | Assertion::IsNotIdentical(_)
                | Assertion::IsNotIsset
                | Assertion::NotInArray(..)
                | Assertion::ArrayKeyDoesNotExist
                | Assertion::DoesNotHaveArrayKey(_)
                | Assertion::DoesNotHaveExactCount(_)
                | Assertion::DoesNotHaveNonnullEntryForKey(_)
                | Assertion::DoesNotHasAtLeastCount(_)
                | Assertion::EmptyCountable
                | Assertion::Empty
                | Assertion::NotCountable(_)
        )
    }

    #[must_use]
    pub fn has_isset(&self) -> bool {
        matches!(
            self,
            Assertion::IsIsset | Assertion::ArrayKeyExists | Assertion::HasStringArrayAccess | Assertion::IsEqualIsset
        )
    }

    #[must_use]
    pub fn has_equality(&self) -> bool {
        matches!(
            self,
            Assertion::InArray(_)
                | Assertion::HasIntOrStringArrayAccess
                | Assertion::HasStringArrayAccess
                | Assertion::IsEqualIsset
                | Assertion::IsIdentical(_)
                | Assertion::IsNotIdentical(_)
                | Assertion::IsEqual(_)
                | Assertion::IsNotEqual(_)
                | Assertion::HasExactCount(_)
        )
    }

    #[must_use]
    pub fn has_literal_value(&self) -> bool {
        self.get_type().is_some_and(|atomic| {
            atomic.is_literal_int()
                || atomic.is_literal_float()
                || atomic.is_known_literal_string()
                || atomic.is_literal_class_string()
        })
    }

    #[must_use]
    pub fn with_type(&self, atomic: TAtomic) -> Self {
        match self {
            Assertion::IsType(_) => Assertion::IsType(atomic),
            Assertion::IsNotType(_) => Assertion::IsNotType(atomic),
            Assertion::IsStrictSubclassOf(_) => Assertion::IsStrictSubclassOf(atomic),
            Assertion::IsNotStrictSubclassOf(_) => Assertion::IsNotStrictSubclassOf(atomic),
            Assertion::IsIdentical(_) => Assertion::IsIdentical(atomic),
            Assertion::IsNotIdentical(_) => Assertion::IsNotIdentical(atomic),
            Assertion::IsEqual(_) => Assertion::IsEqual(atomic),
            Assertion::IsNotEqual(_) => Assertion::IsNotEqual(atomic),
            _ => self.clone(),
        }
    }

    #[must_use]
    pub fn get_type(&self) -> Option<&TAtomic> {
        match self {
            Assertion::IsIdentical(atomic)
            | Assertion::IsNotIdentical(atomic)
            | Assertion::IsType(atomic)
            | Assertion::IsNotType(atomic)
            | Assertion::IsStrictSubclassOf(atomic)
            | Assertion::IsNotStrictSubclassOf(atomic)
            | Assertion::IsEqual(atomic)
            | Assertion::IsNotEqual(atomic) => Some(atomic),
            _ => None,
        }
    }

    pub fn get_type_mut(&mut self) -> Option<&mut TAtomic> {
        match self {
            Assertion::IsIdentical(atomic)
            | Assertion::IsNotIdentical(atomic)
            | Assertion::IsType(atomic)
            | Assertion::IsNotType(atomic)
            | Assertion::IsStrictSubclassOf(atomic)
            | Assertion::IsNotStrictSubclassOf(atomic)
            | Assertion::IsEqual(atomic)
            | Assertion::IsNotEqual(atomic) => Some(atomic),
            _ => None,
        }
    }

    #[must_use]
    pub fn resolve_templates(&self, codebase: &CodebaseMetadata, template_result: &TemplateResult) -> Vec<Self> {
        match self {
            Assertion::IsType(atomic)
            | Assertion::IsNotType(atomic)
            | Assertion::IsStrictSubclassOf(atomic)
            | Assertion::IsNotStrictSubclassOf(atomic)
            | Assertion::IsIdentical(atomic)
            | Assertion::IsNotIdentical(atomic)
            | Assertion::IsEqual(atomic)
            | Assertion::IsNotEqual(atomic) => {
                let union = TUnion::from_single(Cow::Owned(atomic.clone()));
                let resolved_union = inferred_type_replacer::replace(&union, template_result, codebase);

                let mut result: Vec<Self> =
                    resolved_union.types.into_owned().into_iter().map(|resolved| self.with_type(resolved)).collect();

                if result.is_empty() {
                    result.push(self.with_type(TAtomic::Never));
                }

                result
            }
            Assertion::InArray(union) => {
                let resolved_union = inferred_type_replacer::replace(union, template_result, codebase);

                vec![Assertion::InArray(resolved_union)]
            }
            Assertion::NotInArray(union) => {
                let resolved_union = inferred_type_replacer::replace(union, template_result, codebase);

                vec![Assertion::NotInArray(resolved_union)]
            }
            _ => {
                vec![self.clone()]
            }
        }
    }

    #[must_use]
    pub fn is_negation_of(&self, other: &Assertion) -> bool {
        match self {
            Assertion::Any => false,
            Assertion::Falsy => matches!(other, Assertion::Truthy),
            Assertion::Truthy => matches!(other, Assertion::Falsy),
            Assertion::IsType(atomic) => match other {
                Assertion::IsNotType(other_atomic) => other_atomic == atomic,
                _ => false,
            },
            Assertion::IsNotType(atomic) => match other {
                Assertion::IsType(other_atomic) => other_atomic == atomic,
                _ => false,
            },
            Assertion::IsStrictSubclassOf(atomic) => match other {
                Assertion::IsNotStrictSubclassOf(other_atomic) => other_atomic == atomic,
                _ => false,
            },
            Assertion::IsNotStrictSubclassOf(atomic) => match other {
                Assertion::IsStrictSubclassOf(other_atomic) => other_atomic == atomic,
                _ => false,
            },
            Assertion::IsIdentical(atomic) => match other {
                Assertion::IsNotIdentical(other_atomic) => other_atomic == atomic,
                _ => false,
            },
            Assertion::IsNotIdentical(atomic) => match other {
                Assertion::IsIdentical(other_atomic) => other_atomic == atomic,
                _ => false,
            },
            Assertion::IsEqual(atomic) => match other {
                Assertion::IsNotEqual(other_atomic) => other_atomic == atomic,
                _ => false,
            },
            Assertion::IsNotEqual(atomic) => match other {
                Assertion::IsEqual(other_atomic) => other_atomic == atomic,
                _ => false,
            },
            Assertion::IsEqualIsset => false,
            Assertion::IsIsset => matches!(other, Assertion::IsNotIsset),
            Assertion::IsNotIsset => matches!(other, Assertion::IsIsset),
            Assertion::HasStringArrayAccess => false,
            Assertion::HasIntOrStringArrayAccess => false,
            Assertion::ArrayKeyExists => matches!(other, Assertion::ArrayKeyDoesNotExist),
            Assertion::ArrayKeyDoesNotExist => matches!(other, Assertion::ArrayKeyExists),
            Assertion::HasArrayKey(str) => match other {
                Assertion::DoesNotHaveArrayKey(other_str) => other_str == str,
                _ => false,
            },
            Assertion::DoesNotHaveArrayKey(str) => match other {
                Assertion::HasArrayKey(other_str) => other_str == str,
                _ => false,
            },
            Assertion::HasNonnullEntryForKey(str) => match other {
                Assertion::DoesNotHaveNonnullEntryForKey(other_str) => other_str == str,
                _ => false,
            },
            Assertion::DoesNotHaveNonnullEntryForKey(str) => match other {
                Assertion::HasNonnullEntryForKey(other_str) => other_str == str,
                _ => false,
            },
            Assertion::InArray(union) => match other {
                Assertion::NotInArray(other_union) => other_union == union,
                _ => false,
            },
            Assertion::NotInArray(union) => match other {
                Assertion::InArray(other_union) => other_union == union,
                _ => false,
            },
            Assertion::Empty => matches!(other, Assertion::NonEmpty),
            Assertion::NonEmpty => matches!(other, Assertion::Empty),
            Assertion::NonEmptyCountable(negatable) => *negatable && matches!(other, Assertion::EmptyCountable),
            Assertion::EmptyCountable => matches!(other, Assertion::NonEmptyCountable(true)),
            Assertion::HasExactCount(number) => match other {
                Assertion::DoesNotHaveExactCount(other_number) => other_number == number,
                _ => false,
            },
            Assertion::DoesNotHaveExactCount(number) => match other {
                Assertion::HasExactCount(other_number) => other_number == number,
                _ => false,
            },
            Assertion::HasAtLeastCount(number) => match other {
                Assertion::DoesNotHasAtLeastCount(other_number) => other_number == number,
                _ => false,
            },
            Assertion::DoesNotHasAtLeastCount(number) => match other {
                Assertion::HasAtLeastCount(other_number) => other_number == number,
                _ => false,
            },
            Assertion::IsLessThan(number) => match other {
                Assertion::IsGreaterThanOrEqual(other_number) => other_number == number,
                _ => false,
            },
            Assertion::IsLessThanOrEqual(number) => match other {
                Assertion::IsGreaterThan(other_number) => other_number == number,
                _ => false,
            },
            Assertion::IsGreaterThan(number) => match other {
                Assertion::IsLessThanOrEqual(other_number) => other_number == number,
                _ => false,
            },
            Assertion::IsGreaterThanOrEqual(number) => match other {
                Assertion::IsLessThan(other_number) => other_number == number,
                _ => false,
            },
            Assertion::IsLessThanFromBound(_)
            | Assertion::IsLessThanOrEqualFromBound(_)
            | Assertion::IsGreaterThanFromBound(_)
            | Assertion::IsGreaterThanOrEqualFromBound(_) => false,
            Assertion::IsLessThanVariable(variable) => match other {
                Assertion::IsGreaterThanOrEqualVariable(other_variable) => other_variable == variable,
                _ => false,
            },
            Assertion::IsLessThanOrEqualVariable(variable) => match other {
                Assertion::IsGreaterThanVariable(other_variable) => other_variable == variable,
                _ => false,
            },
            Assertion::IsGreaterThanVariable(variable) => match other {
                Assertion::IsLessThanOrEqualVariable(other_variable) => other_variable == variable,
                _ => false,
            },
            Assertion::IsGreaterThanOrEqualVariable(variable) => match other {
                Assertion::IsLessThanVariable(other_variable) => other_variable == variable,
                _ => false,
            },
            Assertion::StringLengthLessThan(number) => match other {
                Assertion::StringLengthGreaterThanOrEqual(other_number) => other_number == number,
                _ => false,
            },
            Assertion::StringLengthGreaterThanOrEqual(number) => match other {
                Assertion::StringLengthLessThan(other_number) => other_number == number,
                _ => false,
            },
            Assertion::Countable => matches!(other, Assertion::NotCountable(negatable) if *negatable),
            Assertion::NotCountable(_) => matches!(other, Assertion::Countable),
        }
    }

    #[must_use]
    pub fn get_negation(&self) -> Self {
        match self {
            Assertion::Any => Assertion::Any,
            Assertion::Falsy => Assertion::Truthy,
            Assertion::IsType(atomic) => Assertion::IsNotType(atomic.clone()),
            Assertion::IsNotType(atomic) => Assertion::IsType(atomic.clone()),
            Assertion::IsStrictSubclassOf(atomic) => Assertion::IsNotStrictSubclassOf(atomic.clone()),
            Assertion::IsNotStrictSubclassOf(atomic) => Assertion::IsStrictSubclassOf(atomic.clone()),
            Assertion::Truthy => Assertion::Falsy,
            Assertion::IsIdentical(atomic) => Assertion::IsNotIdentical(atomic.clone()),
            Assertion::IsNotIdentical(atomic) => Assertion::IsIdentical(atomic.clone()),
            Assertion::IsEqual(atomic) => Assertion::IsNotEqual(atomic.clone()),
            Assertion::IsNotEqual(atomic) => Assertion::IsEqual(atomic.clone()),
            Assertion::IsIsset => Assertion::IsNotIsset,
            Assertion::IsNotIsset => Assertion::IsIsset,
            Assertion::Empty => Assertion::NonEmpty,
            Assertion::NonEmpty => Assertion::Empty,
            Assertion::NonEmptyCountable(negatable) => {
                if *negatable {
                    Assertion::EmptyCountable
                } else {
                    Assertion::Any
                }
            }
            Assertion::EmptyCountable => Assertion::NonEmptyCountable(true),
            Assertion::ArrayKeyExists => Assertion::ArrayKeyDoesNotExist,
            Assertion::ArrayKeyDoesNotExist => Assertion::ArrayKeyExists,
            Assertion::InArray(union) => Assertion::NotInArray(union.clone()),
            Assertion::NotInArray(union) => Assertion::InArray(union.clone()),
            Assertion::HasExactCount(size) => Assertion::DoesNotHaveExactCount(*size),
            Assertion::DoesNotHaveExactCount(size) => Assertion::HasExactCount(*size),
            Assertion::HasAtLeastCount(size) => Assertion::DoesNotHasAtLeastCount(*size),
            Assertion::DoesNotHasAtLeastCount(size) => Assertion::HasAtLeastCount(*size),
            Assertion::HasArrayKey(str) => Assertion::DoesNotHaveArrayKey(*str),
            Assertion::DoesNotHaveArrayKey(str) => Assertion::HasArrayKey(*str),
            Assertion::HasNonnullEntryForKey(str) => Assertion::DoesNotHaveNonnullEntryForKey(*str),
            Assertion::DoesNotHaveNonnullEntryForKey(str) => Assertion::HasNonnullEntryForKey(*str),
            Assertion::HasStringArrayAccess => Assertion::Any,
            Assertion::HasIntOrStringArrayAccess => Assertion::Any,
            Assertion::IsEqualIsset => Assertion::Any,
            Assertion::IsLessThan(number) => Assertion::IsGreaterThanOrEqual(*number),
            Assertion::IsLessThanOrEqual(number) => Assertion::IsGreaterThan(*number),
            Assertion::IsGreaterThan(number) => Assertion::IsLessThanOrEqual(*number),
            Assertion::IsGreaterThanOrEqual(number) => Assertion::IsLessThan(*number),
            Assertion::IsLessThanFromBound(_)
            | Assertion::IsLessThanOrEqualFromBound(_)
            | Assertion::IsGreaterThanFromBound(_)
            | Assertion::IsGreaterThanOrEqualFromBound(_) => Assertion::Any,
            Assertion::IsLessThanVariable(variable) => Assertion::IsGreaterThanOrEqualVariable(*variable),
            Assertion::IsLessThanOrEqualVariable(variable) => Assertion::IsGreaterThanVariable(*variable),
            Assertion::IsGreaterThanVariable(variable) => Assertion::IsLessThanOrEqualVariable(*variable),
            Assertion::IsGreaterThanOrEqualVariable(variable) => Assertion::IsLessThanVariable(*variable),
            Assertion::StringLengthLessThan(number) => Assertion::StringLengthGreaterThanOrEqual(*number),
            Assertion::StringLengthGreaterThanOrEqual(number) => Assertion::StringLengthLessThan(*number),
            Assertion::Countable => Assertion::NotCountable(true),
            Assertion::NotCountable(_) => Assertion::Countable,
        }
    }

    /// Whether this assertion represents the condition itself and can be used
    /// while constructing the opposite branch.
    ///
    /// Facts inferred from a non-literal range bound are only consequences of
    /// a condition. They are useful in the true branch but are not logically
    /// equivalent to that condition, so negating them would be unsound.
    #[inline]
    #[must_use]
    pub const fn is_negatable(&self) -> bool {
        !matches!(
            self,
            Self::IsLessThanFromBound(_)
                | Self::IsLessThanOrEqualFromBound(_)
                | Self::IsGreaterThanFromBound(_)
                | Self::IsGreaterThanOrEqualFromBound(_)
                | Self::NonEmptyCountable(false)
        )
    }

    /// Returns the expression referenced by a relational assertion.
    #[inline]
    #[must_use]
    pub const fn referenced_variable(&self) -> Option<Word> {
        match self {
            Self::IsLessThanVariable(variable)
            | Self::IsLessThanOrEqualVariable(variable)
            | Self::IsGreaterThanVariable(variable)
            | Self::IsGreaterThanOrEqualVariable(variable) => Some(*variable),
            _ => None,
        }
    }
}
