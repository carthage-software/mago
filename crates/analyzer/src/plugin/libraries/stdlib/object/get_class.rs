use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::object::get_class", "get_class", "Returns the exact name of a final class or an enum");

#[derive(Default)]
pub struct GetClassProvider;

impl Provider for GetClassProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for GetClassProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"get_class")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let object_type = context.get_expression_type(invocation.get_argument(0, &[b"object"])?)?;
        let names = object_type
            .types
            .iter()
            .map(|atomic| {
                let class = context.get_class_like(atomic.get_object_or_enum_name()?)?;
                let is_known = class.name_span.is_some()
                    && class.template_types.is_empty()
                    && (class.flags.is_final() || class.kind.is_enum());

                is_known
                    .then(|| TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::literal(class.original_name))))
            })
            .collect::<Option<Vec<_>>>()?;

        Some(TUnion::from_vec(names))
    }
}
