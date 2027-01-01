<?php

declare(strict_types=1);

/**
 * @param array<array-key, int> $any
 */
function spread_keeps_array_key(array $any): ?int
{
    $all = [...$any];

    return $all['name'] ?? null;
}

/**
 * @param array<int|string, int> $any
 *
 * @return list<int>
 */
function spread_with_string_keys_is_not_a_list(array $any): array
{
    return [...$any]; // @mago-expect analysis:invalid-return-statement
}

/**
 * @template K of int
 *
 * @param array<K, int> $ints
 *
 * @return list<int>
 */
function spread_with_int_keys_is_a_list(array $ints): array
{
    return [...$ints];
}
