use memchr::memmem;

use mago_word::Word;
use mago_word::concat_word;

use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::template::variance::Variance;
use crate::ttype::union::TUnion;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TReferenceMemberSelector {
    /// A wildcard member selector, e.g., `Foo::*`.
    Wildcard,
    /// A specific member name, e.g., `Foo::bar`.
    Identifier(Word),
    /// A member that starts with a specific prefix, e.g., `Foo::bar*`.
    StartsWith(Word),
    /// A member that ends with a specific suffix, e.g., `Foo::*bar`.
    EndsWith(Word),
    /// A member that contains a specific substring, e.g., `Foo::*bar*`.
    Contains(Word),
    Pattern(Word),
}

impl TReferenceMemberSelector {
    /// Returns true if this selector matches the given member name.
    #[inline]
    #[must_use]
    pub fn matches(&self, name: Word) -> bool {
        match self {
            Self::Wildcard => true,
            Self::Identifier(n) => *n == name,
            Self::StartsWith(prefix) => name.as_bytes().starts_with(prefix.as_bytes()),
            Self::EndsWith(suffix) => name.as_bytes().ends_with(suffix.as_bytes()),
            Self::Contains(infix) => contains_bytes(name.as_bytes(), infix.as_bytes()),
            Self::Pattern(pattern) => matches_pattern(name.as_bytes(), pattern.as_bytes()),
        }
    }
}

#[inline]
fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|window| window == needle)
}

fn matches_pattern(name: &[u8], pattern: &[u8]) -> bool {
    let mut parts = pattern.split(|byte| *byte == b'*');
    let Some(mut rest) = parts.next().and_then(|prefix| name.strip_prefix(prefix)) else {
        return false;
    };

    let Some(suffix) = parts.next_back() else {
        return rest.is_empty();
    };

    for part in parts {
        let Some(position) = memmem::find(rest, part) else {
            return false;
        };

        rest = &rest[position + part.len()..];
    }

    rest.ends_with(suffix)
}

/// Selector variants usable for global-constant references.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TGlobalReferenceSelector {
    Identifier(Word),
    /// A global constant whose name starts with a given prefix, e.g. `FILTER_FLAG_*`.
    StartsWith(Word),
    /// A global constant whose name ends with a given suffix, e.g. `*_SUFFIX`.
    EndsWith(Word),
    Fallback {
        name: Word,
        fallback: Word,
    },
}

impl TGlobalReferenceSelector {
    /// Returns true if this selector matches the given constant name.
    #[inline]
    #[must_use]
    pub fn matches(&self, name: Word) -> bool {
        match self {
            Self::Identifier(identifier) => name == *identifier,
            Self::Fallback { name: primary, fallback } => name == *primary || name == *fallback,
            Self::StartsWith(prefix) => name.as_bytes().starts_with(prefix.as_bytes()),
            Self::EndsWith(suffix) => name.as_bytes().ends_with(suffix.as_bytes()),
        }
    }
}

/// Represents an unresolved reference to a symbol or a class-like member.
///
/// These require context (e.g., symbol tables, codebase analysis) to be resolved
/// into a concrete type (`TObject`, `TEnum`, constant type, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(clippy::box_collection, reason = "Keep the collection header off the stack to shrink every TAtomic.")]
pub enum TReference {
    /// A reference to a symbol name (class, interface, trait, enum, ..etc).
    /// Example: `Foo`, `Bar<int>`, `T`.
    Symbol {
        /// The potentially qualified name identifier being referenced.
        name: Word,
        /// Generic arguments provided at the reference site, e.g., the `<int>` in `Foo<int>`.
        /// Kept original name `type_params` as requested for fields.
        parameters: Option<Vec<TUnion>>,
        variances: Option<Box<Vec<Variance>>>,
        /// Represents additional types in an intersection type (`&B&S` part of `A&B&S`).
        /// Contains other *atomic* types (boxed due to potential recursion).
        intersection_types: Option<Box<Vec<TAtomic>>>,
    },
    /// A reference to a member within a class-like scope (class constant, enum case).
    /// Example: `Client::THRESHOLD`, `Status::Ok`.
    Member {
        /// The FQCN of the class-like structure containing the member.
        class_like_name: Word,
        /// The name of the member being referenced (constant name, case name).
        member_selector: TReferenceMemberSelector,
    },
    /// A reference to a global constant or a wildcard, e.g. `FILTER_FLAG_*` or `*_SUFFIX`.
    /// Resolved at expansion time against the codebase's global constants.
    Global {
        /// Selects an exact name, prefix, or suffix.
        selector: TGlobalReferenceSelector,
    },
}

impl TReference {
    /// Creates a class-like member reference.
    #[inline]
    #[must_use]
    pub fn new_member(class_like_name: Word, member_selector: TReferenceMemberSelector) -> Self {
        TReference::Member { class_like_name, member_selector }
    }
}

impl TType for TReference {
    fn append_child_nodes<'types>(&'types self, children: &mut Vec<TypeRef<'types>>) {
        if let TReference::Symbol { parameters, intersection_types, .. } = self {
            if let Some(params) = parameters {
                for param in params {
                    children.push(TypeRef::Union(param));
                }
            }

            if let Some(intersection_types) = intersection_types {
                for atomic in intersection_types.iter() {
                    children.push(TypeRef::Atomic(atomic));
                }
            }
        }
    }

    fn can_be_intersected(&self) -> bool {
        matches!(self, TReference::Symbol { .. })
    }

    fn get_intersection_types(&self) -> Option<&[TAtomic]> {
        match self {
            TReference::Symbol { intersection_types, .. } => intersection_types.as_deref().map(Vec::as_slice),
            _ => None,
        }
    }

    fn get_intersection_types_mut(&mut self) -> Option<&mut Vec<TAtomic>> {
        match self {
            TReference::Symbol { intersection_types, .. } => intersection_types.as_deref_mut(),
            _ => None,
        }
    }

    fn has_intersection_types(&self) -> bool {
        match self {
            TReference::Symbol { intersection_types, .. } => intersection_types.as_ref().is_some_and(|v| !v.is_empty()),
            _ => false,
        }
    }

    fn add_intersection_type(&mut self, intersection_type: TAtomic) -> bool {
        match self {
            TReference::Symbol { intersection_types, .. } => {
                if let Some(intersection_types) = intersection_types {
                    intersection_types.push(intersection_type);
                } else {
                    *intersection_types = Some(Box::new(vec![intersection_type]));
                }

                true
            }
            _ => false,
        }
    }

    fn needs_population(&self) -> bool {
        true
    }

    fn is_expandable(&self) -> bool {
        true
    }

    fn get_id(&self) -> Word {
        match self {
            TReference::Symbol { name, .. } => {
                concat_word!(b"unknown-ref(", name, b")")
            }
            TReference::Member { class_like_name, member_selector } => match member_selector {
                TReferenceMemberSelector::Wildcard => {
                    concat_word!(b"unknown-ref(", class_like_name, b"::*)")
                }
                TReferenceMemberSelector::Identifier(member_name) | TReferenceMemberSelector::Pattern(member_name) => {
                    concat_word!(b"unknown-ref(", class_like_name, b"::", member_name, b")")
                }
                TReferenceMemberSelector::StartsWith(member_name) => {
                    concat_word!(b"unknown-ref(", class_like_name, b"::", member_name, b"*)")
                }
                TReferenceMemberSelector::EndsWith(member_name) => {
                    concat_word!(b"unknown-ref(", class_like_name, b"::*", member_name, b")")
                }
                TReferenceMemberSelector::Contains(member_name) => {
                    concat_word!(b"unknown-ref(", class_like_name, b"::*", member_name, b"*)")
                }
            },
            TReference::Global { selector } => match selector {
                TGlobalReferenceSelector::Identifier(name) => concat_word!(b"unknown-global-ref(", name, b")"),
                TGlobalReferenceSelector::Fallback { name, fallback } => {
                    concat_word!(b"unknown-global-ref(", name, b" ?? ", fallback, b")")
                }
                TGlobalReferenceSelector::StartsWith(name) => {
                    concat_word!(b"unknown-global-ref(", name, b"*)")
                }
                TGlobalReferenceSelector::EndsWith(name) => {
                    concat_word!(b"unknown-global-ref(*", name, b")")
                }
            },
        }
    }
}
