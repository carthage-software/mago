//! PHP array function providers.

mod array_all;
mod array_column;
mod array_diff_key;
mod array_filter;
mod array_flip;
mod array_is_list;
mod array_key_exists;
mod array_map;
mod array_merge;
mod array_merge_recursive;
mod array_pad;
mod array_replace;
mod array_shift_pop;
mod array_sum;
mod compact;
pub(crate) mod count;
mod range;

pub use array_all::ArrayAllAssertionProvider;
pub use array_column::ArrayColumnProvider;
pub use array_diff_key::ArrayDiffKeyProvider;
pub use array_filter::ArrayFilterProvider;
pub use array_flip::ArrayFlipProvider;
pub use array_is_list::ArrayIsListProvider;
pub use array_key_exists::ArrayKeyExistsProvider;
pub use array_map::ArrayMapProvider;
pub use array_merge::ArrayMergeProvider;
pub use array_merge_recursive::ArrayMergeRecursiveProvider;
pub use array_pad::ArrayPadProvider;
pub use array_replace::ArrayReplaceProvider;
pub use array_shift_pop::ArrayPopProvider;
pub use array_shift_pop::ArrayShiftProvider;
pub use array_sum::ArrayProductProvider;
pub use array_sum::ArraySumProvider;
pub use compact::CompactProvider;
pub use count::CountProvider;
pub use range::RangeProvider;
