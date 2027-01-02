//! `UnitEnum::cases()` return type provider.

use std::sync::Arc;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::r#enum::TEnum;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_word::word;

use crate::invocation::MethodInvocationKind;
use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::method::MethodReturnTypeProvider;
use crate::plugin::provider::method::MethodTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::enum::cases", "UnitEnum::cases", "Returns non-empty-list for enums with at least one case");

// Use wildcard for class since all enums implement UnitEnum
static TARGETS: [MethodTarget; 1] = [MethodTarget::any_class(b"cases")];

/// Provider for the `UnitEnum::cases()` method.
///
/// Returns `non-empty-list<EnumType>` for enums with at least one case,
/// or `list<EnumType>` for enums with no cases (edge case).
#[derive(Default)]
pub struct EnumCasesProvider;

impl Provider for EnumCasesProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl MethodReturnTypeProvider for EnumCasesProvider {
    fn targets() -> &'static [MethodTarget] {
        &TARGETS
    }

    fn get_return_type(
        &self,
        _context: &ProviderContext<'_, '_, '_>,
        _class_name: &[u8],
        _method_name: &[u8],
        invocation_info: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let method_context = invocation_info.invocation.target.get_method_context()?;
        let class_metadata = method_context.class_like_metadata;

        if !class_metadata.kind.is_enum() {
            if method_context.invocation_kind != MethodInvocationKind::Instance
                || !(class_metadata.name.as_bytes() == b"unitenum"
                    || class_metadata.all_parent_interfaces.contains(&word(b"unitenum")))
            {
                return None;
            }

            let case = match &method_context.class_type {
                StaticClassType::Object(object) => TAtomic::Object(object.clone()),
                StaticClassType::Generic(parameter) => TAtomic::GenericParameter(parameter.clone()),
                _ => return None,
            };

            return Some(wrap_atomic(TAtomic::Array(TArray::List(TList::new_non_empty(Arc::new(wrap_atomic(case)))))));
        }

        let enum_type = TUnion::from_atomic(TAtomic::Object(TObject::Enum(TEnum {
            name: class_metadata.original_name,
            case: None,
        })));

        if class_metadata.enum_cases.is_empty() {
            Some(TUnion::from_atomic(TAtomic::Array(TArray::List(TList::new(Arc::new(enum_type))))))
        } else {
            Some(TUnion::from_atomic(TAtomic::Array(TArray::List(TList::new_non_empty(Arc::new(enum_type))))))
        }
    }
}
