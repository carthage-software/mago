//! PHP array function providers.

mod array_all;
mod array_column;
mod array_diff_key;
mod array_filter;
mod array_find;
mod array_flip;
mod array_is_list;
mod array_key_exists;
mod array_keys;
mod array_map;
mod array_merge;
mod array_merge_recursive;
mod array_pad;
mod array_replace;
mod array_shift_pop;
mod array_slice;
mod array_sum;
mod compact;
pub(crate) mod count;
mod in_array;
mod range;

pub use array_all::ArrayAllAssertionProvider;
pub use array_column::ArrayColumnProvider;
pub use array_diff_key::ArrayDiffKeyProvider;
pub use array_filter::ArrayFilterProvider;
pub use array_find::ArrayFindProvider;
pub use array_flip::ArrayFlipProvider;
pub use array_is_list::ArrayIsListAssertionProvider;
pub use array_is_list::ArrayIsListProvider;
pub use array_key_exists::ArrayKeyExistsProvider;
pub use array_keys::ArrayKeysProvider;
pub use array_map::ArrayMapProvider;
pub use array_merge::ArrayMergeProvider;
pub use array_merge_recursive::ArrayMergeRecursiveProvider;
pub use array_pad::ArrayPadProvider;
pub use array_replace::ArrayReplaceProvider;
pub use array_shift_pop::ArrayPopProvider;
pub use array_shift_pop::ArrayShiftProvider;
pub use array_slice::ArraySliceProvider;
pub use array_sum::ArrayProductProvider;
pub use array_sum::ArraySumProvider;
pub use compact::CompactProvider;
pub use count::CountProvider;
pub use in_array::InArrayHaystackProvider;
pub use range::RangeProvider;

use std::borrow::Cow;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::union::TUnion;

/// The type a template argument stands for: each template in `union` replaced by its bound.
fn with_template_bounds(union: &TUnion) -> Cow<'_, TUnion> {
    if !union.types.iter().any(|atomic| matches!(atomic, TAtomic::GenericParameter(_))) {
        return Cow::Borrowed(union);
    }

    let mut types = Vec::with_capacity(union.types.len());
    for atomic in union.types.iter() {
        match atomic {
            TAtomic::GenericParameter(parameter) => {
                types.extend(with_template_bounds(&parameter.constraint).types.iter().cloned());
            }
            atomic => types.push(atomic.clone()),
        }
    }

    Cow::Owned(TUnion::from_vec(types))
}
