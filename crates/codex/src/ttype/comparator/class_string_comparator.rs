use std::borrow::Cow;
use std::sync::Arc;

use mago_word::Word;
use mago_word::word;

use crate::metadata::CodebaseMetadata;
use crate::misc::GenericParent;
use crate::symbol::SymbolKind;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::r#enum::TEnum;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
use crate::ttype::atomic::scalar::string::TString;
use crate::ttype::atomic::scalar::string::TStringLiteral;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::atomic_comparator;
use crate::ttype::union::TUnion;

#[inline]
pub fn is_contained_by(
    codebase: &CodebaseMetadata,
    input_scalar: &TScalar,
    container_class_string: &TClassLikeString,
    inside_assertion: bool,
    atomic_comparison_result: &mut ComparisonResult,
) -> bool {
    if let Some(container_kind) = container_class_string.kind()
        && container_kind != TClassLikeStringKind::Class
    {
        let input_kind = match input_scalar {
            TScalar::ClassLikeString(TClassLikeString::Literal { value }) => {
                class_like_kind(codebase, value.as_bytes())
            }
            TScalar::ClassLikeString(input_class_string) => input_class_string.kind().filter(|kind| {
                *kind != TClassLikeStringKind::Class
                    && (*kind != TClassLikeStringKind::ClassOrEnum || container_kind != TClassLikeStringKind::Enum)
            }),
            _ => input_scalar.get_known_literal_string_value().and_then(|value| class_like_kind(codebase, value)),
        };

        if input_kind.is_some_and(|kind| {
            kind != container_kind
                && !(container_kind == TClassLikeStringKind::ClassOrEnum
                    && matches!(kind, TClassLikeStringKind::Class | TClassLikeStringKind::Enum))
        }) {
            return false;
        }
    }

    let parameter = |name: Word, constraint: &Arc<TAtomic>, entity: GenericParent| {
        let constraint = without_type_parameters(Cow::Borrowed(constraint.as_ref())).into_owned();

        TAtomic::GenericParameter(TGenericParameter::new(name, Arc::new(TUnion::from_atomic(constraint)), entity))
    };

    if let (
        TScalar::ClassLikeString(TClassLikeString::Generic {
            parameter_name: input_name,
            defining_entity: input_entity,
            constraint: input_constraint,
            ..
        }),
        TClassLikeString::Generic { parameter_name, defining_entity, constraint, .. },
    ) = (input_scalar, container_class_string)
        && (input_name != parameter_name || input_entity != defining_entity)
    {
        return atomic_comparator::is_contained_by(
            codebase,
            &parameter(*input_name, input_constraint, *input_entity),
            &parameter(*parameter_name, constraint, *defining_entity),
            inside_assertion,
            atomic_comparison_result,
        );
    }

    let fake_container_type = match container_class_string {
        TClassLikeString::Any { .. } => Cow::Owned(TAtomic::Object(TObject::Any)),
        TClassLikeString::Literal { value } => {
            if let Some(str_value) = input_scalar.get_known_literal_string_value()
                && is_valid_class_string(str_value)
                && str_value.eq_ignore_ascii_case(value.as_bytes())
            {
                return true;
            }

            if let Some(literal_class_string) = input_scalar.get_literal_class_string_value()
                && literal_class_string.as_bytes().eq_ignore_ascii_case(value.as_bytes())
            {
                return true;
            }

            // A literal class-string names exactly one class, so a class-string that may name a
            // subclass does not fit inside it.
            if matches!(input_scalar, TScalar::ClassLikeString(_)) {
                return false;
            }

            Cow::Owned(class_name_object(codebase, *value))
        }
        TClassLikeString::Generic { parameter_name, defining_entity, constraint, .. }
            if names_a_class(input_scalar) =>
        {
            Cow::Owned(parameter(*parameter_name, constraint, *defining_entity))
        }
        TClassLikeString::Generic { constraint, .. } | TClassLikeString::OfType { constraint, .. } => {
            Cow::Borrowed(constraint.as_ref())
        }
    };

    let fake_input_type = match input_scalar {
        TScalar::String(TString { literal: Some(TStringLiteral::Value(string_value)), .. }) => {
            if !is_valid_class_string(string_value.as_bytes()) {
                return false;
            }

            Cow::Owned(class_name_object(codebase, *string_value))
        }
        TScalar::ClassLikeString(input_class_string) => match input_class_string {
            // Every enum implements `UnitEnum`.
            TClassLikeString::Any { kind: TClassLikeStringKind::Enum } => Cow::Owned(unit_enum_object()),
            TClassLikeString::Any { .. } => {
                return matches!(fake_container_type.as_ref(), TAtomic::Object(TObject::Any));
            }
            TClassLikeString::Literal { value } => Cow::Owned(class_name_object(codebase, *value)),
            TClassLikeString::Generic { kind: TClassLikeStringKind::Enum, constraint, .. }
            | TClassLikeString::OfType { kind: TClassLikeStringKind::Enum, constraint } => {
                let mut constraint = constraint.as_ref().clone();
                if constraint.can_be_intersected() {
                    constraint.add_intersection_type(unit_enum_object());
                }

                Cow::Owned(constraint)
            }
            TClassLikeString::Generic { constraint, .. } | TClassLikeString::OfType { constraint, .. } => {
                Cow::Borrowed(constraint.as_ref())
            }
        },
        _ => {
            return false;
        }
    };

    atomic_comparator::is_contained_by(
        codebase,
        without_type_parameters(fake_input_type).as_ref(),
        without_type_parameters(fake_container_type).as_ref(),
        inside_assertion,
        atomic_comparison_result,
    )
}

fn names_a_class(input_scalar: &TScalar) -> bool {
    match input_scalar {
        TScalar::ClassLikeString(TClassLikeString::Literal { .. }) => true,
        TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. }) => {
            matches!(constraint.as_ref(), TAtomic::Object(TObject::Named(_) | TObject::Enum(_)))
        }
        _ => false,
    }
}

fn unit_enum_object() -> TAtomic {
    TAtomic::Object(TObject::Named(TNamedObject::new(word("UnitEnum"))))
}

fn without_type_parameters(object: Cow<'_, TAtomic>) -> Cow<'_, TAtomic> {
    match object.as_ref() {
        TAtomic::Object(TObject::Named(named)) if named.type_parameters.is_some() => {
            let mut named = named.clone();
            named.type_parameters = None;

            Cow::Owned(TAtomic::Object(TObject::Named(named)))
        }
        _ => object,
    }
}

fn class_like_kind(codebase: &CodebaseMetadata, name: &[u8]) -> Option<TClassLikeStringKind> {
    let name = name.strip_prefix(b"\\").unwrap_or(name);

    Some(match codebase.get_class_like(name)?.kind {
        SymbolKind::Class => TClassLikeStringKind::Class,
        SymbolKind::Interface => TClassLikeStringKind::Interface,
        SymbolKind::Enum => TClassLikeStringKind::Enum,
        SymbolKind::Trait => TClassLikeStringKind::Trait,
    })
}

fn class_name_object(codebase: &CodebaseMetadata, name: Word) -> TAtomic {
    let name = name.as_bytes().strip_prefix(b"\\").map_or(name, word);

    if codebase.enum_exists(name.as_bytes()) {
        TAtomic::Object(TObject::Enum(TEnum::new(name)))
    } else {
        TAtomic::Object(TObject::Named(TNamedObject::new(name)))
    }
}

fn is_valid_class_string(bytes: &[u8]) -> bool {
    let len = bytes.len();

    if len == 0 || bytes[len - 1] == b'\\' {
        return false;
    }

    let mut i = usize::from(bytes[0] == b'\\');
    if i >= len {
        return false;
    }

    let mut part_start = true;

    while i < len {
        let b = bytes[i];

        if b == b'\\' {
            if part_start {
                return false; // empty part
            }

            part_start = true;
        } else if part_start {
            if !(b.is_ascii_alphabetic() || b == b'_') {
                return false;
            }

            part_start = false;
        } else if !(b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80) {
            return false;
        }

        i += 1;
    }

    !part_start
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_class_string() {
        assert!(is_valid_class_string(b"A"));
        assert!(is_valid_class_string(b"_A"));
        assert!(is_valid_class_string(b"A1"));
        assert!(is_valid_class_string(b"A\\B"));
        assert!(is_valid_class_string(b"\\A\\B"));
        assert!(is_valid_class_string("café".as_bytes()));
    }

    #[test]
    fn test_invalid_class_string() {
        assert!(!is_valid_class_string(b""));
        assert!(!is_valid_class_string(b"1A"));
        assert!(!is_valid_class_string(b"A-B"));
        assert!(!is_valid_class_string(b"A\\"));
        assert!(!is_valid_class_string(b"\\"));
        assert!(!is_valid_class_string(b"A\\\\B"));
        assert!(!is_valid_class_string(b"A B"));
    }
}
