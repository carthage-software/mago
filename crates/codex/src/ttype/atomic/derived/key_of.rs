use std::sync::Arc;

use mago_word::Word;
use mago_word::concat_word;

use crate::metadata::CodebaseMetadata;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::r#enum::TEnum;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::get_array_parameters;
use crate::ttype::union::TUnion;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TKeyOf(Arc<TUnion>);

impl TKeyOf {
    #[must_use]
    pub fn new(object: Arc<TUnion>) -> Self {
        Self(object)
    }

    #[inline]
    #[must_use]
    pub fn get_target_type(&self) -> &TUnion {
        &self.0
    }

    #[inline]
    pub fn get_target_type_mut(&mut self) -> &mut TUnion {
        Arc::make_mut(&mut self.0)
    }

    #[must_use]
    pub fn get_key_of_targets(
        target_types: &[TAtomic],
        codebase: &CodebaseMetadata,
        retain_generics: bool,
    ) -> Option<TUnion> {
        let mut key_types = vec![];

        for target in target_types {
            match target {
                TAtomic::Array(array) => {
                    let (array_key_type, _) = get_array_parameters(array, codebase);

                    key_types.extend(array_key_type.types.iter().cloned());
                }
                TAtomic::Iterable(iterable) => {
                    key_types.extend(iterable.get_key_type().types.iter().cloned());
                }
                TAtomic::Object(TObject::Enum(TEnum { case: Some(case), .. })) => {
                    key_types.push(TAtomic::Scalar(TScalar::literal_string(*case)));
                }
                TAtomic::Object(object) => {
                    let Some(metadata) = object.get_name().and_then(|name| codebase.get_class_like(name.as_bytes()))
                    else {
                        continue;
                    };

                    if metadata.kind.is_enum() {
                        key_types.extend(
                            metadata.enum_cases.keys().map(|case| TAtomic::Scalar(TScalar::literal_string(*case))),
                        );
                    } else if metadata.kind.is_interface()
                        && (metadata.flags.is_enum_interface()
                            || codebase.is_instance_of(metadata.name.as_bytes(), b"unitenum"))
                    {
                        key_types.push(TAtomic::Scalar(TScalar::string()));
                    }
                }
                TAtomic::GenericParameter(parameter) => {
                    if retain_generics {
                        key_types.push(TAtomic::GenericParameter(parameter.clone()));
                    } else if let Some(generic_key_types) =
                        Self::get_key_of_targets(parameter.get_constraint().types.as_ref(), codebase, retain_generics)
                    {
                        key_types.extend(generic_key_types.types.into_owned());
                    }
                }
                _ => {}
            }
        }

        if key_types.is_empty() { None } else { Some(TUnion::from_vec(key_types)) }
    }
}

impl TType for TKeyOf {
    fn append_child_nodes<'types>(&'types self, children: &mut Vec<TypeRef<'types>>) {
        children.extend([TypeRef::Union(&self.0)]);
    }

    fn needs_population(&self) -> bool {
        self.0.needs_population()
    }

    fn is_expandable(&self) -> bool {
        true
    }

    fn get_id(&self) -> Word {
        concat_word!(b"key-of<", self.0.get_id(), b">")
    }
}
