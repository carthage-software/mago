<?php

declare(strict_types=1);

/**
 * @param 0 $count
 */
function count_skips_optional_never_items_takes_zero(int $count): int
{
    return $count;
}

/**
 * @param array{a?: never, b?: never} $shape
 * @param array{a: int, b?: never} $one
 *
 * @return 1
 */
function count_skips_optional_never_items(array $shape, array $one): int
{
    count_skips_optional_never_items_takes_zero(count($shape));

    return count($one);
}
