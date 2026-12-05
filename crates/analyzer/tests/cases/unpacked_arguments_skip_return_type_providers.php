<?php

declare(strict_types=1);

/**
 * @param list<int> $list
 *
 * @return non-negative-int
 */
function unpacked_count(array $list): int
{
    return count(...[$list]);
}

/** @param list<int> $list */
function unpacked_count_is_not_one(array $list): bool
{
    return count(...[$list]) === 3;
}
