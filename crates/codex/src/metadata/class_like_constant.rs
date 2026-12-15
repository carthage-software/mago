use mago_php_version::PHPVersion;
use mago_php_version::PHPVersionRange;

use mago_span::HasSpan;
use mago_span::Span;
use mago_word::Word;

use crate::metadata::CodebaseMetadata;
use crate::metadata::attribute::AttributeMetadata;
use crate::metadata::flags::MetadataFlags;
use crate::metadata::ttype::TypeMetadata;
use crate::metadata::version_constraint::VersionConstraint;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator;
use crate::ttype::expander::StaticClassType;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::expander::expand_union;
use crate::ttype::intersect_union_types;
use crate::ttype::store_ints_as_floats;
use crate::ttype::union::TUnion;
use crate::visibility::Visibility;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ClassLikeConstantMetadata {
    pub attributes: Vec<AttributeMetadata>,
    pub name: Word,
    pub span: Span,
    pub visibility: Visibility,
    pub type_declaration: Option<TypeMetadata>,
    pub type_metadata: Option<TypeMetadata>,
    pub inferred_type: Option<TUnion>,
    pub flags: MetadataFlags,
    #[cfg_attr(feature = "serde", serde(default))]
    pub(crate) explicit_docblock_flags: MetadataFlags,
    pub version_constraint: VersionConstraint,
}

impl ClassLikeConstantMetadata {
    #[must_use]
    pub fn new(name: Word, span: Span, visibility: Visibility, flags: MetadataFlags) -> Self {
        Self {
            attributes: Vec::new(),
            name,
            span,
            visibility,
            type_declaration: None,
            type_metadata: None,
            inferred_type: None,
            flags,
            explicit_docblock_flags: MetadataFlags::empty(),
            version_constraint: VersionConstraint::unconstrained(),
        }
    }

    pub fn set_type_declaration(&mut self, type_declaration: TypeMetadata) {
        if self.type_metadata.is_none() {
            self.type_metadata = Some(type_declaration.clone());
        }

        self.type_declaration = Some(type_declaration);
    }

    /// Narrows a value of this constant, declared in `class`, to its native type, which PHP enforces.
    #[must_use]
    pub fn narrow_to_native_type(&self, value: TUnion, class: Word, codebase: &CodebaseMetadata) -> TUnion {
        let Some(declaration) = &self.type_declaration else {
            return value;
        };

        let mut declared = declaration.type_union.clone();
        expand_union(
            codebase,
            &mut declared,
            &TypeExpansionOptions {
                self_class: Some(class),
                static_class_type: StaticClassType::Name(class),
                ..Default::default()
            },
        );

        let value = store_ints_as_floats(&declared, value);

        let contained = |input: &TUnion, container: &TUnion| {
            union_comparator::is_contained_by(
                codebase,
                input,
                container,
                false,
                false,
                false,
                &mut ComparisonResult::new(),
            )
        };

        if contained(&value, &declared) {
            value
        } else if contained(&declared, &value) {
            declared
        } else {
            intersect_union_types(&value, &declared, codebase).filter(|narrowed| !narrowed.is_never()).unwrap_or(value)
        }
    }

    /// Returns `true` when this class constant is available in the given PHP
    /// version.
    #[inline]
    #[must_use]
    pub fn is_available_in_version(&self, version: PHPVersion) -> bool {
        self.version_constraint.allows_version(version)
    }

    /// Returns `true` when this class constant is available across the entire
    /// supplied [`PHPVersionRange`].
    #[inline]
    #[must_use]
    pub fn is_available_in_version_range(&self, range: PHPVersionRange) -> bool {
        self.version_constraint.allows_version_range(range)
    }
}

impl HasSpan for ClassLikeConstantMetadata {
    fn span(&self) -> Span {
        self.span
    }
}
