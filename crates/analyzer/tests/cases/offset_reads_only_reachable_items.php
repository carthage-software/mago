<?php

declare(strict_types=1);

/**
 * @param list{string, int} $list
 * @param 1|5 $index
 */
function literal_index_union_partly_outside_a_list(array $list, int $index): null|int
{
    // @mago-expect analysis:possibly-undefined-int-array-index
    return $list[$index];
}

/**
 * @param list{string, int, bool} $list
 * @param 1|2 $index
 */
function literal_index_union_inside_a_list(array $list, int $index): int|bool
{
    return $list[$index];
}

/** @param array{0: int, name: string, ...<string, float>} $shape */
function int_offset_skips_string_keyed_fallback(array $shape, int $index): null|int
{
    return $shape[$index] ?? null;
}
