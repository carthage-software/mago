<?php

declare(strict_types=1);

/**
 * @param array{a: int, b: string} $arr
 * @param 'a'|'c' $k
 */
function isset_literal_union_key_sealed(array $arr, string $k): int
{
    if (isset($arr[$k])) {
        return $arr[$k];
    }

    return 0;
}

/**
 * @param array{a?: int, b?: int, c: string} $arr
 * @param 'a'|'b' $k
 */
function isset_literal_union_key_two(array $arr, string $k): int
{
    if (isset($arr[$k])) {
        return $arr[$k];
    }

    return 0;
}

/**
 * @param array{a?: int, b?: string} $arr
 * @param 'a'|'b' $k
 */
function isset_literal_union_key_mixed_values(array $arr, string $k): int
{
    if (isset($arr[$k])) {
        return $arr[$k];
    }

    return 0;
}
