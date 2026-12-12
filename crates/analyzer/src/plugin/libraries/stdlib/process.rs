use std::collections::BTreeMap;

use mago_codex::assertion::Assertion;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::get_resource;
use mago_codex::ttype::union::TUnion;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::assertion::FunctionAssertionProvider;
use crate::plugin::provider::assertion::InvocationAssertions;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::process::proc_open",
    "proc_open",
    "Keys the pipes of proc_open() by the pipe descriptors of a literal descriptor spec",
);

#[derive(Default)]
pub struct ProcOpenPipesProvider;

impl Provider for ProcOpenPipesProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionAssertionProvider for ProcOpenPipesProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"proc_open")
    }

    fn get_assertions(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<InvocationAssertions> {
        invocation.get_argument(2, &[b"pipes"])?;

        let descriptor_spec = context.get_expression_type(invocation.get_argument(1, &[b"descriptor_spec"])?)?;
        let [TAtomic::Array(descriptor_spec)] = descriptor_spec.types.as_ref() else {
            return None;
        };

        let mut pipes = BTreeMap::new();
        let mut add = |descriptor: i64, optional: bool, value: &TUnion| -> Option<()> {
            if opens_pipe(value)? {
                pipes.insert(ArrayKey::Integer(descriptor), (optional, get_resource()));
            }

            Some(())
        };

        match descriptor_spec {
            _ if descriptor_spec.is_empty() => {}
            TArray::List(list) if list.element_type.is_never() => {
                for (index, (optional, value)) in list.known_elements.as_ref()?.iter() {
                    add(i64::try_from(*index).ok()?, *optional, value)?;
                }
            }
            TArray::Keyed(keyed) if keyed.parameters.is_none() => {
                for (key, (optional, value)) in keyed.known_items.as_ref()?.iter() {
                    let ArrayKey::Integer(descriptor) = key else {
                        return None;
                    };

                    add(*descriptor, *optional, value)?;
                }
            }
            _ => return None,
        }

        let pipes = if pipes.is_empty() { TKeyedArray::new() } else { TKeyedArray::new().with_known_items(pipes) };

        let mut assertions = InvocationAssertions::new();
        assertions.add_immediate(word("$pipes"), vec![Assertion::IsType(TAtomic::Array(TArray::Keyed(pipes)))]);

        Some(assertions)
    }
}

fn opens_pipe(descriptor: &TUnion) -> Option<bool> {
    match descriptor.types.as_ref() {
        [TAtomic::Resource(_)] => Some(false),
        [TAtomic::Array(array)] => {
            let kind = match array {
                TArray::List(list) => &list.known_elements.as_ref()?.get(&0)?.1,
                TArray::Keyed(keyed) => &keyed.known_items.as_ref()?.get(&ArrayKey::Integer(0))?.1,
            };

            match kind.get_single_literal_string_value()? {
                b"pipe" | b"socket" | b"pty" => Some(true),
                b"file" | b"redirect" | b"null" => Some(false),
                _ => None,
            }
        }
        _ => None,
    }
}
