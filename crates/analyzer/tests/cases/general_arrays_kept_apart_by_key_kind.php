<?php

declare(strict_types=1);

/** @param array<int, string>|array<string, string> $value */
function general_arrays_take_either(array $value): void {}

/**
 * @param array<int, string> $ints
 * @param array<string, int> $strings
 *
 * @return array<int, string>|array<string, int>
 */
function general_arrays_kept_apart_by_key_kind(array $ints, array $strings, bool $flag): array
{
    $either = $flag ? $ints : $strings;

    return $either;
}

/**
 * @param array<int, string> $ints
 * @param array<string, string> $strings
 */
function general_arrays_passed_on(array $ints, array $strings, bool $flag): void
{
    general_arrays_take_either($flag ? $ints : $strings);
}

/**
 * @param array<int, string> $ints
 * @param array<array-key, int> $keys
 *
 * @return array<array-key, int|string>
 */
function general_arrays_with_mixed_keys_merge(array $ints, array $keys, bool $flag): array
{
    return $flag ? $ints : $keys;
}
