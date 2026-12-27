use std::borrow::Cow;
use std::sync::Arc;

use mago_word::Word;
use mago_word::concat_word;

use crate::metadata::CodebaseMetadata;
use crate::misc::GenericParent;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::key::ArrayKey;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator;
use crate::ttype::expander;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

impl TKeyedArray {
    #[must_use]
    pub fn get_key_template(&self) -> Option<Word> {
        let (key, _) = self.parameters.as_ref()?;
        let name = get_key_template_name(key.types.first()?)?;

        key.types.iter().all(|atomic| get_key_template_name(atomic) == Some(name)).then_some(name)
    }

    pub(super) fn get_key_template_id(&self) -> Option<Word> {
        let (key_type, _) = self.parameters.as_ref()?;
        let parameters = self.get_key_template_parameters_id()?;
        let is_class_string_map = !matches!(key_type.types.as_ref(), [TAtomic::GenericParameter(_)]);

        Some(concat_word!(
            if self.non_empty { b"non-empty-".as_slice() } else { b"".as_slice() },
            if is_class_string_map { b"class-string-map<".as_slice() } else { b"array<".as_slice() },
            parameters,
            b">"
        ))
    }

    pub(super) fn get_key_template_parameters_id(&self) -> Option<Word> {
        let name = self.get_key_template()?;
        let (key_type, value_type) = self.parameters.as_ref()?;
        let bound = get_key_template_bound(key_type);
        let bound_id = bound.get_id();
        let template = TGenericParameter::new(name, Arc::new(bound), GenericParent::ArrayKey).get_id();
        let value = replace_bytes(
            value_type.get_id().as_bytes(),
            concat_word!(b"(", template, b")").as_bytes(),
            name.as_bytes(),
        );

        Some(concat_word!(name, b" of ", bound_id, b", ", &value))
    }

    #[must_use]
    pub fn specialize(&self, key: Option<&TUnion>, codebase: &CodebaseMetadata) -> Cow<'_, Self> {
        let (Some(name), Some((key_type, value_type))) = (self.get_key_template(), &self.parameters) else {
            return Cow::Borrowed(self);
        };

        let bound = get_key_template_bound(key_type);
        let argument = key
            .and_then(|key| get_key_template_argument(key_type, key, codebase))
            .filter(|argument| {
                union_comparator::is_contained_by(
                    codebase,
                    argument,
                    &bound,
                    false,
                    false,
                    false,
                    &mut ComparisonResult::new(),
                )
            })
            .unwrap_or_else(|| bound.clone());

        let replace = |union: &TUnion, argument: TUnion| {
            let mut result = TemplateResult::default();
            result.add_lower_bound(name, GenericParent::ArrayKey, argument);
            let mut replaced = inferred_type_replacer::replace(union, &result, codebase);
            expander::expand_union(codebase, &mut replaced, &TypeExpansionOptions::default());
            Arc::new(replaced)
        };

        Cow::Owned(Self { parameters: Some((replace(key_type, bound), replace(value_type, argument))), ..self.clone() })
    }

    pub fn add_key_template_entry(&mut self, key: ArrayKey, codebase: &CodebaseMetadata) {
        if self.get_key_template().is_none()
            || self.known_items.as_ref().is_some_and(|items| items.contains_key(&key))
            || !self.parameters.as_ref().is_some_and(|(key_type, _)| {
                union_comparator::can_be_identical(codebase, &key.to_general_union(), key_type)
            })
        {
            return;
        }

        let entry = self
            .specialize(Some(&key.to_union()), codebase)
            .parameters
            .as_ref()
            .map(|(_, value_type)| (true, value_type.as_ref().clone()));
        if let Some(entry) = entry {
            Arc::make_mut(self.known_items.get_or_insert_default()).insert(key, entry);
        }
    }

    #[must_use]
    pub fn accepts_entry(&self, key: &TUnion, value: &TUnion, codebase: &CodebaseMetadata) -> bool {
        self.specialize(Some(key), codebase).parameters.as_ref().is_some_and(|(key_type, value_type)| {
            [(key, key_type), (value, value_type)].into_iter().all(|(input, container)| {
                union_comparator::is_contained_by(
                    codebase,
                    input,
                    container,
                    false,
                    false,
                    false,
                    &mut ComparisonResult::new(),
                )
            })
        })
    }
}

impl TArray {
    #[must_use]
    pub fn specialize(&self, key: Option<&TUnion>, codebase: &CodebaseMetadata) -> Cow<'_, Self> {
        match self {
            Self::Keyed(array) => match array.specialize(key, codebase) {
                Cow::Borrowed(_) => Cow::Borrowed(self),
                Cow::Owned(array) => Cow::Owned(Self::Keyed(array)),
            },
            Self::List(_) => Cow::Borrowed(self),
        }
    }
}

fn replace_bytes(mut haystack: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
    let mut replaced = Vec::with_capacity(haystack.len());
    while let Some(position) = memchr::memmem::find(haystack, needle) {
        replaced.extend_from_slice(&haystack[..position]);
        replaced.extend_from_slice(replacement);
        haystack = &haystack[position + needle.len()..];
    }

    replaced.extend_from_slice(haystack);
    replaced
}

fn get_key_template_name(atomic: &TAtomic) -> Option<Word> {
    match atomic {
        TAtomic::GenericParameter(TGenericParameter {
            parameter_name,
            defining_entity: GenericParent::ArrayKey,
            ..
        })
        | TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
            parameter_name,
            defining_entity: GenericParent::ArrayKey,
            ..
        })) => Some(*parameter_name),
        _ => None,
    }
}

fn get_key_template_bound(key_type: &TUnion) -> TUnion {
    TUnion::from_vec(
        key_type
            .types
            .iter()
            .flat_map(|atomic| match atomic {
                TAtomic::GenericParameter(parameter) => parameter.constraint.types.to_vec(),
                TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic { constraint, .. })) => {
                    vec![constraint.as_ref().clone()]
                }
                _ => vec![],
            })
            .collect(),
    )
}

fn get_key_template_argument(key_type: &TUnion, key: &TUnion, codebase: &CodebaseMetadata) -> Option<TUnion> {
    if matches!(key_type.types.as_ref(), [TAtomic::GenericParameter(_)]) {
        return Some(key.clone());
    }

    let mut objects = Vec::with_capacity(key.types.len());
    for atomic in key.types.iter() {
        match atomic {
            TAtomic::Scalar(TScalar::ClassLikeString(class_string)) => {
                objects.push(class_string.get_object_type(codebase));
            }
            TAtomic::Scalar(TScalar::String(string)) => {
                let name = string.get_known_literal_atom()?;
                codebase.get_class_like(name.as_bytes())?;
                objects.push(TClassLikeString::literal(name).get_object_type(codebase));
            }
            TAtomic::GenericParameter(parameter) => {
                objects
                    .extend(get_key_template_argument(key_type, &parameter.constraint, codebase)?.types.into_owned());
            }
            _ => return None,
        }
    }

    Some(TUnion::from_vec(objects))
}
