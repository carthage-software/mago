<?php

declare(strict_types=1);

/**
 * @param list<array<string, string|null>> $rows
 *
 * @return list<string|null>
 */
function names(array $rows): array
{
    return array_column($rows, 'name');
}

/**
 * @param list<array{id: int, ...<string, string>}> $rows
 *
 * @return list<string>
 */
function other_names(array $rows): array
{
    return array_column($rows, 'name');
}

/**
 * @param list<array<string, string|null>> $rows
 *
 * @return list<array<string, string|null>>
 */
function whole_rows(array $rows): array
{
    return array_column($rows, null);
}

/**
 * @param list<array{id: int, name: string}> $rows
 *
 * @return list<array{id: int, name: string}|int|string>
 */
function any_column(array $rows, ?string $column): array
{
    return array_column($rows, $column);
}
