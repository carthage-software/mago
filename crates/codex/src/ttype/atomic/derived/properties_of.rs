use std::collections::BTreeMap;
use std::sync::Arc;

use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use crate::metadata::CodebaseMetadata;
use crate::symbol::SymbolKind;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::key::ArrayKey;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::derived::TDerived;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::r#enum::TEnum;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::comparator::atomic_comparator::property_self_class;
use crate::ttype::comparator::atomic_comparator::specialize_property_type;
use crate::ttype::expander::StaticClassType;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::expander::expand_union;
use crate::ttype::get_mixed;
use crate::ttype::get_non_empty_string;
use crate::ttype::union::TUnion;
use crate::visibility::Visibility;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TPropertiesOf {
    pub visibility: Option<Visibility>,
    pub target_type: Arc<TUnion>,
}

impl TPropertiesOf {
    #[inline]
    #[must_use]
    pub fn new(target_type: Arc<TUnion>) -> Self {
        TPropertiesOf { visibility: None, target_type }
    }

    #[inline]
    #[must_use]
    pub fn public(target_type: Arc<TUnion>) -> Self {
        TPropertiesOf { visibility: Some(Visibility::Public), target_type }
    }

    #[inline]
    #[must_use]
    pub fn protected(target_type: Arc<TUnion>) -> Self {
        TPropertiesOf { visibility: Some(Visibility::Protected), target_type }
    }

    #[inline]
    #[must_use]
    pub fn private(target_type: Arc<TUnion>) -> Self {
        TPropertiesOf { visibility: Some(Visibility::Private), target_type }
    }

    #[inline]
    #[must_use]
    pub const fn visibility(&self) -> Option<Visibility> {
        self.visibility
    }

    #[inline]
    #[must_use]
    pub fn get_target_type(&self) -> &TUnion {
        &self.target_type
    }

    #[inline]
    pub fn get_target_type_mut(&mut self) -> &mut TUnion {
        Arc::make_mut(&mut self.target_type)
    }

    /// Extracts properties from the given target types as a keyed array shape,
    /// optionally filtering by visibility.
    ///
    /// Returns `None` if no properties could be extracted.
    ///
    /// For a class like `class User { public string $name; public int $age; }`,
    /// this returns `array{name: string, age: int}`.
    ///
    /// For an enum like `enum Color: string { case Red = 'red'; ... }`,
    /// this returns `array{name: 'Red'|'Green'|'Blue', value: 'red'|'green'|'blue'}`.
    ///
    /// For non-final classes, the result is an unsealed array (with `parameters = (string, mixed)`)
    /// to indicate that subclasses may have additional properties.
    #[inline]
    #[must_use]
    pub fn get_properties_of_targets(
        target_types: &[TAtomic],
        codebase: &CodebaseMetadata,
        visibility_filter: Option<Visibility>,
        _retain_generics: bool,
    ) -> Option<TAtomic> {
        let mut known_items: BTreeMap<ArrayKey, (bool, TUnion)> = BTreeMap::new();
        // Track whether we need an unsealed array (for non-final classes)
        let mut needs_unsealed = false;
        let mut resolved_any = false;

        for target in target_types {
            match target {
                TAtomic::Object(TObject::Named(named)) => {
                    let Some(class_like_metadata) = codebase.get_class_like(named.name.as_bytes()) else {
                        continue;
                    };

                    resolved_any = true;

                    // Non-final classes (not enums, interfaces, or traits) need unsealed arrays
                    // since subclasses may have additional properties
                    if class_like_metadata.kind == SymbolKind::Class && !class_like_metadata.flags.is_final() {
                        needs_unsealed = true;
                    }

                    for (prop_name, declaring_class) in &class_like_metadata.declaring_property_ids {
                        let Some(declaring_metadata) = codebase.get_class_like(declaring_class.as_bytes()) else {
                            continue;
                        };

                        let Some(property_metadata) = declaring_metadata.properties.get(prop_name) else {
                            continue;
                        };

                        if property_metadata.flags.is_static() {
                            continue;
                        }

                        // Filter by visibility if specified
                        if let Some(required_visibility) = visibility_filter
                            && property_metadata.read_visibility != required_visibility
                        {
                            continue;
                        }

                        let property_type =
                            property_metadata.type_metadata.as_ref().map_or_else(get_mixed, |type_metadata| {
                                let mut property_type = specialize_property_type(
                                    codebase,
                                    &type_metadata.type_union,
                                    class_like_metadata,
                                    named.get_type_parameters(),
                                )
                                .into_owned();

                                if property_type.is_expandable()
                                    && !property_type.get_all_child_nodes().into_iter().any(|node| {
                                        matches!(node, TypeRef::Atomic(TAtomic::Derived(TDerived::PropertiesOf(_))))
                                    })
                                {
                                    expand_union(
                                        codebase,
                                        &mut property_type,
                                        &TypeExpansionOptions {
                                            self_class: Some(property_self_class(
                                                codebase,
                                                class_like_metadata,
                                                Some(*declaring_class),
                                            )),
                                            static_class_type: StaticClassType::Object(TObject::Named(named.clone())),
                                            ..Default::default()
                                        },
                                    );
                                }

                                property_type
                            });
                        let key = ArrayKey::String(Word::from(prop_name.as_bytes().trim_prefix(b"$")));

                        if let Some((_, existing_union)) = known_items.get_mut(&key) {
                            for atomic in property_type.types.iter() {
                                if !existing_union.types.contains(atomic) {
                                    let mut types = existing_union.types.to_vec();
                                    types.push(atomic.clone());
                                    *existing_union = TUnion::from_vec(types);
                                }
                            }
                        } else {
                            known_items.insert(key, (false, property_type));
                        }
                    }
                }
                TAtomic::Object(TObject::Enum(TEnum { name: enum_name, case: specific_case })) => {
                    // Enums have built-in properties:
                    // - `name`: always present (the case name as a literal string)
                    // - `value`: only for backed enums (the backing value)
                    // Note: Enums are always final in PHP, so we don't need to make the array unsealed
                    let Some(class_like_metadata) = codebase.get_class_like(enum_name.as_bytes()) else {
                        continue;
                    };

                    resolved_any = true;

                    // Collect case names (and values for backed enums)
                    let mut name_types = vec![];
                    let mut value_types = vec![];

                    let cases_to_process: Vec<_> = if let Some(case_name) = specific_case {
                        // Specific case: only process that case
                        class_like_metadata.enum_cases.get(case_name).into_iter().collect()
                    } else {
                        // All cases
                        class_like_metadata.enum_cases.values().collect()
                    };

                    for case_metadata in cases_to_process {
                        // `name` property: literal string of the case name
                        name_types.push(TAtomic::Scalar(TScalar::literal_string(case_metadata.name)));

                        // `value` property: only for backed enums
                        if let Some(value_type) = &case_metadata.value_type {
                            value_types.push(value_type.clone());
                        }
                    }

                    // Add `name` property (all enums have this)
                    if !name_types.is_empty() {
                        let name_key = ArrayKey::String(word("name"));
                        if let Some((_, existing_union)) = known_items.get_mut(&name_key) {
                            let mut types = existing_union.types.to_vec();
                            types.extend(name_types);
                            *existing_union = TUnion::from_vec(types);
                        } else {
                            known_items.insert(name_key, (false, TUnion::from_vec(name_types)));
                        }
                    }

                    // Add `value` property (only backed enums have this)
                    if !value_types.is_empty() {
                        let value_key = ArrayKey::String(word("value"));
                        if let Some((_, existing_union)) = known_items.get_mut(&value_key) {
                            let mut types = existing_union.types.to_vec();
                            types.extend(value_types);
                            *existing_union = TUnion::from_vec(types);
                        } else {
                            known_items.insert(value_key, (false, TUnion::from_vec(value_types)));
                        }
                    }
                }
                TAtomic::GenericParameter(parameter) if parameter.get_constraint().is_objecty() => {
                    let Some(TAtomic::Array(TArray::Keyed(bound))) = Self::get_properties_of_targets(
                        parameter.get_constraint().types.as_ref(),
                        codebase,
                        visibility_filter,
                        false,
                    ) else {
                        needs_unsealed = true;
                        continue;
                    };

                    resolved_any = true;
                    needs_unsealed |= bound.parameters.is_some();
                    for (key, (optional, property_type)) in bound.known_items.iter().flat_map(|items| items.iter()) {
                        if let Some((_, existing_union)) = known_items.get_mut(key) {
                            let mut types = existing_union.types.to_vec();
                            types.extend(
                                property_type
                                    .types
                                    .iter()
                                    .filter(|atomic| !existing_union.types.contains(atomic))
                                    .cloned(),
                            );
                            *existing_union = TUnion::from_vec(types);
                        } else {
                            known_items.insert(*key, (*optional, property_type.clone()));
                        }
                    }
                }
                _ => {}
            }
        }

        if known_items.is_empty() && !needs_unsealed && !resolved_any {
            None
        } else {
            let has_known_items = !known_items.is_empty();
            let mut keyed_array = TKeyedArray::new().with_known_items(known_items);

            if needs_unsealed {
                keyed_array = keyed_array.with_parameters(Arc::new(get_non_empty_string()), Arc::new(get_mixed()));
            }

            if has_known_items {
                keyed_array = keyed_array.with_non_empty(true);
            }

            Some(TAtomic::Array(TArray::Keyed(keyed_array)))
        }
    }
}

impl TType for TPropertiesOf {
    fn append_child_nodes<'types>(&'types self, children: &mut Vec<TypeRef<'types>>) {
        children.extend([TypeRef::Union(&self.target_type)]);
    }

    fn needs_population(&self) -> bool {
        self.target_type.needs_population()
    }

    fn is_expandable(&self) -> bool {
        true
    }

    fn get_id(&self) -> Word {
        if let Some(visibility) = &self.visibility {
            concat_word!(visibility.as_bytes(), b"-properties-of<", self.target_type.get_id(), b">")
        } else {
            concat_word!(b"properties-of<", self.target_type.get_id(), b">")
        }
    }
}
