<?php

declare(strict_types=1);

/** @param array<string, int> $a */
function array_is_list_string_keys(array $a): int
{
    if (array_is_list($a)) {
        return count($a);
    }

    return -1;
}

/**
 * @param array<string, string> $map
 *
 * @return array{}
 */
function array_is_list_string_keys_gives_empty(array $map): array
{
    if (array_is_list($map)) {
        return $map;
    }

    return [];
}

/** @param non-empty-array<string, int> $a */
function array_is_list_non_empty_string_keys(array $a): int
{
    if (array_is_list($a)) {
        return 1;
    }

    return 0;
}

/**
 * @param array<array-key, mixed> $value
 *
 * @psalm-assert list<mixed> $value
 */
function array_is_list_assert_list(array $value): void
{
}

/**
 * @param array<string, int> $a
 *
 * @return array{}
 */
function array_is_list_asserted(array $a): array
{
    array_is_list_assert_list($a);

    return $a;
}

/**
 * @param list<int> $l
 *
 * @return true
 */
function array_is_list_of_list(array $l): bool
{
    return array_is_list($l);
}

/** @param array<int, int> $a */
function array_is_list_of_int_keys(array $a): bool
{
    return array_is_list($a);
}
