<?php

declare(strict_types=1);

/**
 * @param int<1, 3>|int<8, 10> $start
 *
 * @return non-empty-list<int<1, 10>>
 */
function range_of_union(int $start): array
{
    return range($start, 10);
}

/**
 * @param int<0, max> $start
 *
 * @return non-empty-list<non-negative-int>
 */
function range_of_open_bound(int $start): array
{
    return range($start, 3);
}
