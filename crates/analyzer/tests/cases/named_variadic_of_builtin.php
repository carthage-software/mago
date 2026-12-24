<?php

declare(strict_types=1);

/**
 * @param array<int> $first
 * @param array<int> $second
 */
function merge(array $first, array $second): int
{
    // @mago-expect analysis:invalid-named-argument
    $merged = array_merge(arrays: $first);
    // @mago-expect analysis:invalid-named-argument
    $common = array_intersect(array: $first, arrays: $second);

    return count($merged) + count($common);
}

function variadic(int ...$numbers): int
{
    return array_sum($numbers);
}

function user_defined(): int
{
    return variadic(numbers: 1);
}
