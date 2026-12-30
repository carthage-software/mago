use mago_allocator::Arena;
use mago_names::scope::NamespaceScope;
use mago_phpdoc_syntax::PHPDocParser;
use mago_phpdoc_syntax::cst::AssertSubject;
use mago_phpdoc_syntax::cst::Document;
use mago_phpdoc_syntax::cst::ParamTagValue;
use mago_phpdoc_syntax::cst::Tag;
use mago_phpdoc_syntax::cst::TagValue;
use mago_phpdoc_syntax::cst::TagVendor;
use mago_phpdoc_syntax::cst::TypeAliasTagValue;
use mago_phpdoc_syntax::cst::TypelessParamTagValue;
use mago_phpdoc_syntax::cst::r#type::Type;
use mago_span::HasSpan;
use mago_syntax::cst::Trivia;
use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use crate::metadata::class_like::TemplateTypes;
use crate::metadata::flags::MetadataFlags;
use crate::metadata::ttype::TypeMetadata;
use crate::misc::GenericParent;
use crate::scanner::Context;
use crate::scanner::ttype::get_type_metadata_from_type;
use crate::ttype::builder;
use crate::ttype::error::TypeError;
use crate::ttype::get_mixed;
use crate::ttype::resolution::TypeResolutionContext;
use crate::ttype::template::GenericTemplate;

const VENDORS_BY_ASCENDING_TRUST: [Option<TagVendor>; 5] =
    [None, Some(TagVendor::Phan), Some(TagVendor::PhpStan), Some(TagVendor::Psalm), Some(TagVendor::Mago)];

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum HookParamTag<'arena> {
    Typed(ParamTagValue<'arena>),
    Typeless(TypelessParamTagValue<'arena>),
}

impl<'arena> HookParamTag<'arena> {
    #[must_use]
    pub fn get_type(&self) -> Option<&'arena Type<'arena>> {
        match self {
            HookParamTag::Typed(value) => Some(value.r#type),
            HookParamTag::Typeless(_) => None,
        }
    }
}

mago_span::span_of_variants!(HookParamTag<'_>, Typed, Typeless);

pub fn parse_docblock<'arena, A>(context: &Context<'_, 'arena, A>, node: impl HasSpan) -> Option<Document<'arena>>
where
    A: Arena,
{
    let docblock = context.get_docblock(node)?;

    Some(parse_docblock_trivia(context, docblock))
}

pub fn parse_docblock_trivia<'arena, A>(
    context: &Context<'_, 'arena, A>,
    docblock: &'arena Trivia<'arena>,
) -> Document<'arena>
where
    A: Arena,
{
    PHPDocParser::parse_without_trivia(context.arena, docblock.value, docblock.span)
}

pub fn find_most_trusted_tag<'arena, T>(
    document: &Document<'arena>,
    mut extract: impl FnMut(&'arena Tag<'arena>) -> Option<T>,
) -> Option<T> {
    let mut selected: Option<(Option<TagVendor>, T)> = None;
    for tag in document.tags() {
        if selected.as_ref().is_some_and(|(vendor, _)| tag.vendor < *vendor) {
            continue;
        }

        if let Some(value) = extract(tag) {
            selected = Some((tag.vendor, value));
        }
    }

    selected.map(|(_, value)| value)
}

pub(super) fn scan_type_alias(
    alias: &TypeAliasTagValue<'_>,
    owner: Word,
    classname: Option<Word>,
    type_context: &TypeResolutionContext,
    scope: &NamespaceScope,
) -> Result<(TemplateTypes, TypeMetadata), TypeError> {
    let mut templates = TemplateTypes::default();
    let Some(list) = alias.templates else {
        return Ok((templates, get_type_metadata_from_type(alias.r#type, classname, type_context, scope)?));
    };

    let entity = GenericParent::FunctionLike((owner, concat_word!("!", alias.alias.value)));
    let mut type_context = type_context.clone();
    for entry in list.entries.iter() {
        let get_type = |ty| builder::get_union_from_type(ty, scope, &type_context, classname);
        let bound = entry.template.bound.map_or_else(|| Ok(get_mixed()), |bound| get_type(bound.r#type))?;
        let default = entry.template.default.map(|default| get_type(default.r#type)).transpose()?;
        let name = word(entry.template.name.value);
        let definition = GenericTemplate::new(entity, bound).with_default(default);

        templates.insert(name, definition.clone());
        type_context = type_context.with_template_definition(name, vec![definition]);
    }

    let body = get_type_metadata_from_type(alias.r#type, classname, &type_context, scope)?;

    Ok((templates, body))
}

/// Applies a docblock tag shared by every declaration metadata kind.
///
/// Returns whether the tag was handled.
#[inline]
pub fn apply_docblock_flag(
    flags: &mut MetadataFlags,
    explicit_docblock_flags: &mut MetadataFlags,
    flag: MetadataFlags,
    value: bool,
) {
    flags.set(flag, value);
    explicit_docblock_flags.insert(flag);
}

#[inline]
pub fn apply_common_metadata_flag(
    flags: &mut MetadataFlags,
    explicit_docblock_flags: &mut MetadataFlags,
    value: &TagValue<'_>,
) -> bool {
    let (flag, enabled) = match value {
        TagValue::Deprecated(_) => (MetadataFlags::DEPRECATED, true),
        TagValue::NotDeprecated(_) => (MetadataFlags::DEPRECATED, false),
        TagValue::Internal(_) => (MetadataFlags::INTERNAL, true),
        TagValue::Experimental(_) => (MetadataFlags::EXPERIMENTAL, true),
        TagValue::Api(_) => (MetadataFlags::API, true),
        _ => return false,
    };

    apply_docblock_flag(flags, explicit_docblock_flags, flag, enabled);

    true
}

#[inline]
pub fn apply_function_like_metadata_flag(
    flags: &mut MetadataFlags,
    explicit_docblock_flags: &mut MetadataFlags,
    value: &TagValue<'_>,
) -> bool {
    if apply_common_metadata_flag(flags, explicit_docblock_flags, value) {
        return true;
    }

    let (flag, enabled) = match value {
        TagValue::Pure(_) => (MetadataFlags::PURE, true),
        TagValue::Impure(_) => (MetadataFlags::PURE, false),
        TagValue::ExternalMutationFree(_) => (MetadataFlags::EXTERNAL_MUTATION_FREE, true),
        TagValue::MustUse(_) => (MetadataFlags::MUST_USE, true),
        TagValue::NoNamedArguments(_) => (MetadataFlags::NO_NAMED_ARGUMENTS, true),
        TagValue::SuspendsFiber(_) => (MetadataFlags::SUSPENDS_FIBER, true),
        TagValue::MutationFree(_) => {
            apply_docblock_flag(flags, explicit_docblock_flags, MetadataFlags::MUTATION_FREE, true);
            apply_docblock_flag(flags, explicit_docblock_flags, MetadataFlags::EXTERNAL_MUTATION_FREE, true);

            return true;
        }
        _ => return false,
    };

    apply_docblock_flag(flags, explicit_docblock_flags, flag, enabled);

    true
}

#[inline]
pub fn apply_class_like_metadata_flag(
    flags: &mut MetadataFlags,
    explicit_docblock_flags: &mut MetadataFlags,
    value: &TagValue<'_>,
) -> bool {
    if apply_common_metadata_flag(flags, explicit_docblock_flags, value) {
        return true;
    }

    let flag = match value {
        TagValue::ConsistentConstructor(_) => MetadataFlags::CONSISTENT_CONSTRUCTOR,
        TagValue::ConsistentTemplates(_) => MetadataFlags::CONSISTENT_TEMPLATES,
        TagValue::NoNamedArguments(_) => MetadataFlags::NO_NAMED_ARGUMENTS,
        _ => return false,
    };

    apply_docblock_flag(flags, explicit_docblock_flags, flag, true);

    true
}

/// The tags of a docblock ordered from the least trusted vendor to the most trusted, so the most trusted is applied last.
pub fn tags_by_ascending_trust<'document, 'arena>(
    document: &'document Document<'arena>,
) -> impl Iterator<Item = &'arena Tag<'arena>> + 'document {
    VENDORS_BY_ASCENDING_TRUST
        .into_iter()
        .flat_map(move |vendor| document.tags().filter(move |tag| tag.vendor == vendor))
}

pub fn for_each_tag_by_ascending_trust<'arena>(
    document: &Document<'arena>,
    mut apply: impl FnMut(&'arena Tag<'arena>),
) {
    for vendor in VENDORS_BY_ASCENDING_TRUST {
        for tag in document.tags() {
            if tag.vendor == vendor {
                apply(tag);
            }
        }
    }
}

pub fn assertion_subject_word(subject: &AssertSubject<'_>) -> Word {
    match subject {
        AssertSubject::Parameter { variable } => word(variable.value),
        AssertSubject::Method { object, method, .. } => {
            concat_word!(assertion_subject_word(object).as_bytes(), b"->", method.value, b"()")
        }
        AssertSubject::Property { object, property, .. } => {
            concat_word!(assertion_subject_word(object).as_bytes(), b"->", property.value)
        }
    }
}
