<?php

declare(strict_types=1);

/**
 * @param array<int<0, 4>, string> $values
 */
function append_widens_general_array_keys_take(array $values): void
{
}

/**
 * @param array<int<0, 3>, string> $values
 */
function append_widens_general_array_keys(array $values): void
{
    $values[] = 'x';

    append_widens_general_array_keys_take($values);
}

/**
 * @param array<string, int> $values
 *
 * @return non-empty-array<int|string, int>
 */
function append_to_string_keyed_array(array $values): array
{
    $values[] = 1;

    return $values;
}
