<?php

declare(strict_types=1);

/**
 * @param non-empty-list<array{v: int}> $rows
 * @return non-empty-list<int>
 */
function values(array $rows): array
{
    return array_column($rows, 'v');
}

/**
 * @param non-empty-list<array{k: string, v: int}> $rows
 * @return non-empty-array<string, int>
 */
function indexed(array $rows): array
{
    return array_column($rows, 'v', 'k');
}

/**
 * @param non-empty-list<array{k: string, v: int}> $rows
 * @return non-empty-array<string, array{k: string, v: int}>
 */
function whole_rows(array $rows): array
{
    return array_column($rows, null, 'k');
}

/**
 * @param non-empty-list<array{v?: int}> $rows
 * @return non-empty-list<int>
 */
function optional_column(array $rows): array
{
    // @mago-expect analysis:invalid-return-statement
    return array_column($rows, 'v');
}

/**
 * @param list<array{v: int}> $rows
 * @return non-empty-list<int>
 */
function maybe_empty(array $rows): array
{
    // @mago-expect analysis:invalid-return-statement
    return array_column($rows, 'v');
}
