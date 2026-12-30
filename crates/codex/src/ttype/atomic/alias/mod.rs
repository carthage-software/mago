use std::borrow::Cow;

use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use crate::metadata::CodebaseMetadata;
use crate::metadata::class_like::ClassLikeMetadata;
use crate::metadata::class_like::TemplateTypes;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

/// Represents a reference to a type alias that needs to be expanded during analysis.
///
/// Unlike regular type expansion during building, `TAlias` preserves the alias
/// reference through population and expands it during analysis. This enables:
/// - Proper reference tracking for go-to-definition
/// - Type ID preservation showing the alias name
/// - Analysis-time expansion with full codebase context
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TAlias {
    /// The FQCN of the class where the alias is defined or imported
    class_name: Word,
    /// The name of the type alias
    alias_name: Word,
    #[cfg_attr(feature = "serde", serde(default))]
    parameters: Option<Vec<TUnion>>,
}

impl TAlias {
    #[must_use]
    pub fn new(class_name: Word, alias_name: Word) -> Self {
        Self { class_name, alias_name, parameters: None }
    }

    #[must_use]
    pub fn with_parameters(mut self, parameters: Option<Vec<TUnion>>) -> Self {
        self.parameters = parameters;
        self
    }

    #[inline]
    #[must_use]
    pub const fn get_class_name(&self) -> Word {
        self.class_name
    }

    #[inline]
    #[must_use]
    pub const fn get_alias_name(&self) -> Word {
        self.alias_name
    }

    #[inline]
    #[must_use]
    pub fn get_parameters(&self) -> Option<&[TUnion]> {
        self.parameters.as_deref()
    }

    #[inline]
    pub fn get_parameters_mut(&mut self) -> Option<&mut Vec<TUnion>> {
        self.parameters.as_mut()
    }

    #[must_use]
    pub fn get_declaration<'codebase>(
        &self,
        codebase: &'codebase CodebaseMetadata,
    ) -> Option<(&'codebase ClassLikeMetadata, Word)> {
        let class_like = codebase.get_class_like(self.class_name.as_bytes())?;
        if class_like.type_aliases.contains_key(&self.alias_name) {
            return Some((class_like, self.alias_name));
        }

        let (source_class, type_alias, _) = class_like.imported_type_aliases.get(&self.alias_name)?;

        Some((
            if source_class == &self.class_name {
                class_like
            } else {
                codebase.get_class_like(source_class.as_bytes())?
            },
            *type_alias,
        ))
    }

    /// Expands this type alias to its actual type.
    ///
    /// Returns None if the alias cannot be resolved.
    #[must_use]
    pub fn resolve<'codebase>(&self, codebase: &'codebase CodebaseMetadata) -> Option<&'codebase TUnion> {
        let (class_like, name) = self.get_declaration(codebase)?;

        Some(&class_like.type_aliases.get(&name)?.type_union)
    }

    #[must_use]
    pub fn instantiate<'codebase>(&self, codebase: &'codebase CodebaseMetadata) -> Option<Cow<'codebase, TUnion>> {
        let (class_like, name) = self.get_declaration(codebase)?;
        let body = &class_like.type_aliases.get(&name)?.type_union;

        Some(match class_like.type_alias_templates.get(&name) {
            Some(templates) => Cow::Owned(replace_alias_templates(body, templates, self.get_parameters(), codebase)),
            None => Cow::Borrowed(body),
        })
    }
}

pub(crate) fn replace_alias_templates(
    body: &TUnion,
    templates: &TemplateTypes,
    arguments: Option<&[TUnion]>,
    codebase: &CodebaseMetadata,
) -> TUnion {
    let mut result = TemplateResult::default();
    for (index, (name, template)) in templates.iter().enumerate() {
        let argument = arguments.and_then(|arguments| arguments.get(index)).cloned().unwrap_or_else(|| {
            inferred_type_replacer::replace(
                template.default.as_ref().unwrap_or(&template.constraint),
                &result,
                codebase,
            )
        });

        result.add_lower_bound(*name, template.defining_entity, argument);
    }

    inferred_type_replacer::replace(body, &result, codebase)
}

impl TType for TAlias {
    fn append_child_nodes<'types>(&'types self, children: &mut Vec<TypeRef<'types>>) {
        children.extend(self.parameters.iter().flatten().map(TypeRef::Union));
    }

    fn needs_population(&self) -> bool {
        self.parameters.iter().flatten().any(TType::needs_population)
    }

    fn is_expandable(&self) -> bool {
        true
    }

    fn get_id(&self) -> Word {
        let name = concat_word!(b"!", self.class_name.as_bytes(), b"::", self.alias_name.as_bytes());
        let Some(parameters) = &self.parameters else {
            return name;
        };

        let mut id = name.as_bytes().to_vec();
        for (index, parameter) in parameters.iter().enumerate() {
            id.extend_from_slice(if index == 0 { b"<" } else { b", " });
            id.extend_from_slice(parameter.get_id().as_bytes());
        }
        id.push(b'>');

        word(&id)
    }
}
