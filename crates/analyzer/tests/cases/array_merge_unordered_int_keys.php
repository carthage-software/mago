<?php

declare(strict_types=1);

/**
 * @param array{5: int, 3: string} $numbers
 */
function array_merge_several_int_keys(array $numbers): int|string
{
    return array_merge(['a' => 1], $numbers)[0];
}

/**
 * @param array{5: int, 3: string} $numbers
 */
function array_merge_several_int_keys_as_string(array $numbers): string
{
    // @mago-expect analysis:invalid-return-statement
    return array_merge(['a' => 1], $numbers)[0];
}

/**
 * @param array{x: int, 7: string} $item
 */
function array_merge_single_int_key(array $item): string
{
    return array_merge(['a' => 1], $item)[0];
}
