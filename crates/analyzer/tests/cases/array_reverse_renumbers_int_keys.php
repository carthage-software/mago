<?php

declare(strict_types=1);

/**
 * @param array<1|2, string> $a
 *
 * @return list<string>
 */
function array_reverse_renumbers_int_keys(array $a): array
{
    return array_reverse($a);
}

/**
 * @return list<string>
 */
function array_reverse_renumbers_a_sparse_list(): array
{
    $a = ['a', 'b', 'c'];
    unset($a[0]);

    return array_reverse($a);
}

/**
 * @param list<string> $a
 *
 * @return list<string>
 */
function array_reverse_of_a_list(array $a): array
{
    return array_reverse($a);
}

/**
 * @param list<string> $a
 *
 * @return array<int, string>
 */
function array_reverse_of_a_list_preserving_keys(array $a): array
{
    return array_reverse($a, true);
}

/**
 * @param array<string, int> $a
 *
 * @return array<string, int>
 */
function array_reverse_keeps_string_keys(array $a): array
{
    return array_reverse($a);
}

/**
 * @param list<string> $a
 *
 * @return list<string>
 */
function array_reverse_preserving_keys_is_not_a_list(array $a): array
{
    // @mago-expect analysis:invalid-return-statement
    return array_reverse($a, true);
}
