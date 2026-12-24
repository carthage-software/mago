<?php

declare(strict_types=1);

/**
 * @param array<non-empty-string|positive-int, string> $values
 *
 * @return array<non-empty-string|non-negative-int, string>
 */
function array_slice_renumbers_int_keys_beside_string_keys(array $values): array
{
    return array_slice($values, 1);
}

/**
 * @param array<non-empty-string|positive-int, string> $values
 *
 * @return array<non-empty-string|positive-int, string>
 */
function array_slice_preserving_keys_keeps_them(array $values): array
{
    return array_slice($values, 1, null, true);
}

/**
 * @param array{name: string, 5: string} $row
 *
 * @return array<'name'|5, string>|list<string>
 */
function array_slice_renumbered_keys_are_not_the_old_ones(array $row): array
{
    // @mago-expect analysis:invalid-return-statement
    return array_slice($row, 0);
}
