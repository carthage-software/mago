use std::borrow::Cow;
use std::collections::BTreeMap;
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
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator;
use crate::ttype::expander;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::template::variance::Variance;
use crate::ttype::union::TUnion;
use crate::ttype::wrap_atomic;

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

    pub(in crate::ttype) fn replace_outer_templates(
        &mut self,
        template_result: &TemplateResult,
        codebase: &CodebaseMetadata,
        polarity: Variance,
    ) -> bool {
        let (Some(name), Some((key_type, value_type))) = (self.get_key_template(), &mut self.parameters) else {
            return false;
        };

        let replace = |union: &TUnion, template_result: &TemplateResult| {
            inferred_type_replacer::replace_with_polarity(union, template_result, codebase, polarity)
        };
        let bound = replace(&get_key_template_bound(key_type), template_result);
        let template =
            TAtomic::GenericParameter(TGenericParameter::new(name, Arc::new(bound.clone()), GenericParent::ArrayKey));

        let mut inner_result = template_result.clone();
        inner_result.projections.remove(&name);
        if let Some(bounds) = inner_result.lower_bounds.get_mut(&name) {
            bounds.remove(&GenericParent::ArrayKey);
        }
        inner_result.add_lower_bound(name, GenericParent::ArrayKey, wrap_atomic(template.clone()));

        *Arc::make_mut(value_type) = replace(value_type, &inner_result);
        *Arc::make_mut(key_type) = if matches!(key_type.types.as_ref(), [TAtomic::GenericParameter(_)]) {
            wrap_atomic(template)
        } else {
            get_class_string_map_key(name, bound)
        };

        true
    }

    #[must_use]
    pub fn get_key_template_bound_and_argument(
        &self,
        key: &TUnion,
        codebase: &CodebaseMetadata,
    ) -> Option<(TUnion, TUnion)> {
        self.get_key_template()?;
        let (key_type, _) = self.parameters.as_ref()?;

        Some((get_key_template_bound(key_type), get_key_template_argument(key_type, key, codebase)?))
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
    pub fn join_key_templates(arrays: &[&Self], renumbers: bool, codebase: &CodebaseMetadata) -> Option<Self> {
        let map = Self::get_shared_key_template(arrays, renumbers, codebase)?;

        let get_item_type = |key: &ArrayKey| {
            map.specialize(Some(&key.to_union()), codebase)
                .parameters
                .as_ref()
                .map(|(_, value_type)| value_type.as_ref().clone())
        };

        let mut known_items = BTreeMap::new();
        for array in arrays {
            let Self::Keyed(array) = array else {
                continue;
            };

            if array.parameters.is_some() {
                for (key, (_, item_type)) in &mut known_items {
                    *item_type = get_item_type(key)?;
                }
            }

            for (key, (optional, item_type)) in array.known_items.iter().flat_map(|items| items.iter()) {
                if !optional {
                    known_items.insert(*key, (false, item_type.clone()));
                } else if let Some((_, known_type)) = known_items.get_mut(key) {
                    *known_type = get_item_type(key)?;
                }
            }
        }

        Some(Self::Keyed(TKeyedArray {
            non_empty: !known_items.is_empty() || arrays.iter().any(|array| array.is_non_empty()),
            known_items: (!known_items.is_empty()).then(|| known_items.into()),
            ..map.clone()
        }))
    }

    pub(in crate::ttype) fn get_shared_key_template<'array>(
        arrays: &[&'array Self],
        renumbers: bool,
        codebase: &CodebaseMetadata,
    ) -> Option<&'array TKeyedArray> {
        arrays.iter().find_map(|array| match array {
            Self::Keyed(map)
                if map.get_key_template().is_some()
                    && arrays.iter().all(|array| array.fits_key_template(map, renumbers, codebase)) =>
            {
                Some(map)
            }
            _ => None,
        })
    }

    fn fits_key_template(&self, map: &TKeyedArray, renumbers: bool, codebase: &CodebaseMetadata) -> bool {
        let Self::Keyed(array) = self else {
            return self.is_empty();
        };

        array.known_items.iter().flat_map(|items| items.iter()).all(|(key, (_, value_type))| {
            !(renumbers && key.is_integer()) && map.accepts_entry(&key.to_union(), value_type, codebase)
        }) && array.parameters.as_ref().is_none_or(|(key_type, value_type)| {
            !(renumbers
                && array
                    .specialize(None, codebase)
                    .parameters
                    .as_ref()
                    .is_some_and(|(key_type, _)| may_be_int(key_type)))
                && key_type.types.iter().all(|key| {
                    names_one_key(key, codebase)
                        && map.accepts_entry(&TUnion::from_atomic(key.clone()), value_type, codebase)
                })
        })
    }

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

#[must_use]
pub fn resolve_free_key_templates(union: TUnion, codebase: &CodebaseMetadata) -> TUnion {
    let mut result = TemplateResult::default();
    for atomic in union.get_template_types() {
        if let Some(name) = get_key_template_name(atomic) {
            let bound = get_key_template_bound(&wrap_atomic(atomic.clone()));
            result.add_lower_bound(name, GenericParent::ArrayKey, bound);
        }
    }

    if result.lower_bounds.is_empty() { union } else { inferred_type_replacer::replace(&union, &result, codebase) }
}

pub(in crate::ttype) fn get_class_string_map_key(name: Word, bound: TUnion) -> TUnion {
    TUnion::from_vec(
        bound
            .types
            .into_owned()
            .into_iter()
            .map(|constraint| {
                TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::generic(
                    TClassLikeStringKind::Class,
                    name,
                    GenericParent::ArrayKey,
                    constraint,
                )))
            })
            .collect(),
    )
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

fn may_be_int(key_type: &TUnion) -> bool {
    key_type.has_int() || key_type.has_array_key() || key_type.has_mixed()
}

fn names_one_key(key: &TAtomic, codebase: &CodebaseMetadata) -> bool {
    match key {
        TAtomic::GenericParameter(parameter) => parameter.constraint.types.iter().all(|constraint| match constraint {
            TAtomic::Scalar(TScalar::ClassLikeString(_)) => names_one_key(constraint, codebase),
            _ => true,
        }),
        TAtomic::Scalar(TScalar::ClassLikeString(class_string)) => match class_string {
            TClassLikeString::Literal { .. } | TClassLikeString::Generic { .. } => true,
            TClassLikeString::Any { .. } => false,
            TClassLikeString::OfType { constraint, .. } => match constraint.as_ref() {
                TAtomic::Object(TObject::Enum(_)) | TAtomic::GenericParameter(_) => true,
                TAtomic::Object(TObject::Named(object)) => {
                    codebase.get_class_like(object.name.as_bytes()).is_some_and(|class| class.flags.is_final())
                }
                _ => false,
            },
        },
        _ => key.get_literal_string_value().is_some() || key.get_literal_int_value().is_some(),
    }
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
