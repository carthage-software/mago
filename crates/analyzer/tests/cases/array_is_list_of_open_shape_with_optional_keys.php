<?php

declare(strict_types=1);

/**
 * @param array{a?: int, ...<string, int>} $values
 * @return array{}|null
 */
function string_rest(array $values): ?array
{
    if (array_is_list($values)) {
        return $values;
    }

    return null;
}

/**
 * @param array{a?: int, ...<int, string>} $values
 * @return list<string>
 */
function int_rest(array $values): array
{
    if (array_is_list($values)) {
        return $values;
    }

    return [];
}

/**
 * @param array{0?: bool, a?: int, ...<int, string>} $values
 * @return list<bool|string>
 */
function int_rest_with_int_key(array $values): array
{
    if (array_is_list($values)) {
        return $values;
    }

    return [];
}

/**
 * @param array{a: int, ...<int, string>} $values
 */
function required_string_key(array $values): int
{
    if (array_is_list($values)) {
        return 1;
    }

    return 0;
}
