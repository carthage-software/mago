<?php

declare(strict_types=1);

/**
 * @param array{a: int, b: string, c: bool} $row
 *
 * @return array{a: int, b: string}
 */
function strip(array $row): array
{
    return array_diff_key($row, ['c' => true]);
}

/**
 * @param list<string> $cells
 *
 * @return list<string>
 */
function without_string_keys(array $cells): array
{
    return array_diff_key($cells, [-1 => true, 'x' => true]);
}

/**
 * @param non-empty-list<int> $numbers
 *
 * @return non-empty-array<int, int>
 */
function without_third(array $numbers): array
{
    return array_diff_key($numbers, [2 => true]);
}
