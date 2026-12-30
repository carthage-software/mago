//! Full types of expressions that a `[` follows and whose arrays have known keys.

use std::rc::Rc;

use foldhash::HashMap;
use foldhash::fast::RandomState;
use indexmap::IndexSet;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::union::TUnion;

#[derive(Debug, Clone, Default)]
pub struct ArrayTypes {
    entries: Box<[Entry]>,
    types: Box<[TUnion]>,
}

#[derive(Debug, Clone)]
struct Entry {
    span: (u32, u32),
    type_index: u32,
}

impl ArrayTypes {
    pub(super) fn collect(source: &[u8], expressions: &HashMap<(u32, u32), Rc<TUnion>>) -> Self {
        let mut entries = Vec::new();
        let mut types: IndexSet<TUnion, RandomState> = IndexSet::default();
        for (&span, union) in expressions {
            if !followed_by_bracket(source, span.1) || !has_known_keys(union) {
                continue;
            }

            let type_index =
                types.get_index_of(union.as_ref()).unwrap_or_else(|| types.insert_full(union.as_ref().clone()).0);
            entries.push(Entry { span, type_index: type_index as u32 });
        }

        entries.sort_unstable_by_key(|entry| (entry.span.1, entry.span.0));
        Self { entries: entries.into_boxed_slice(), types: types.into_iter().collect() }
    }

    /// The type of the outermost expression that ends at `end`.
    #[must_use]
    pub fn ending_at(&self, end: u32) -> Option<&TUnion> {
        let entry = self.entries.get(self.entries.partition_point(|entry| entry.span.1 < end))?;
        (entry.span.1 == end).then(|| &self.types[entry.type_index as usize])
    }
}

fn followed_by_bracket(source: &[u8], end: u32) -> bool {
    source.get(end as usize..).and_then(|rest| rest.iter().find(|byte| !byte.is_ascii_whitespace())) == Some(&b'[')
}

fn has_known_keys(union: &TUnion) -> bool {
    union.types.iter().any(|atomic| match atomic {
        TAtomic::Array(TArray::Keyed(keyed)) => keyed.known_items.is_some(),
        TAtomic::Array(TArray::List(list)) => list.known_elements.is_some(),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mago_codex::ttype::atomic::array::key::ArrayKey;
    use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
    use mago_codex::ttype::get_int;
    use mago_codex::ttype::get_keyed_array;
    use mago_word::word;

    use super::*;

    #[test]
    fn array_types_keep_the_outermost_shape_ending_at_an_offset() {
        let shape = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(
            TKeyedArray::new()
                .with_known_items(BTreeMap::from([(ArrayKey::String(word(b"name")), (false, get_int()))])),
        )));
        let mut source = vec![b' '; 50];
        source[20] = b'[';
        source[30] = b'x';
        let mut expressions = HashMap::default();
        expressions.insert((10, 20), Rc::new(shape.clone()));
        expressions.insert((4, 20), Rc::new(shape.clone()));
        expressions.insert((0, 5), Rc::new(get_int()));
        expressions.insert((30, 40), Rc::new(get_keyed_array(get_int(), get_int())));
        expressions.insert((25, 30), Rc::new(shape.clone()));

        let types = ArrayTypes::collect(&source, &expressions);
        assert_eq!(types.entries.len(), 2);
        assert_eq!(types.ending_at(20), Some(&shape));
        assert_eq!(types.entries[0].span, (4, 20));
        for end in [5, 19, 21, 40] {
            assert!(types.ending_at(end).is_none(), "{end}");
        }
    }
}
