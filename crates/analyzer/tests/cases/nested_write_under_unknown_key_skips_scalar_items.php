<?php

declare(strict_types=1);

/**
 * @param array{name: string, options: array<string, int>} $user
 */
function nested_write_under_unknown_key_keeps_scalar_items(array $user, string $key): string
{
    $user[$key]['done'] = 1;

    return $user['name'];
}

/**
 * @param array<string, int> $options
 */
function nested_write_under_unknown_key_takes_options(array $options): void
{
    echo count($options);
}

/**
 * @param array{name: string, options: array<string, int>} $user
 */
function nested_write_under_unknown_key_keeps_arrays_arrays(array $user, string $key): void
{
    $user[$key]['done'] = 1;

    nested_write_under_unknown_key_takes_options($user['options']);
}

/**
 * @param list{string, array<string, int>} $rows
 */
function nested_write_under_unknown_index_keeps_scalar_items(array $rows, int $index): string
{
    $rows[$index]['done'] = 1;

    return $rows[0];
}
