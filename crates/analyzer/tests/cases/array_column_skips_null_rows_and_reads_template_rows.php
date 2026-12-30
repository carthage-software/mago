<?php

declare(strict_types=1);

/**
 * @param list<array{id: int, name: string}|null> $rows
 *
 * @return list<string>
 */
function array_column_skips_null_rows(array $rows): array
{
    return array_column($rows, 'name');
}

/**
 * @template TRow of array{id: int, name: string}
 *
 * @param list<TRow> $rows
 *
 * @return array<int, string>
 */
function array_column_reads_template_rows(array $rows): array
{
    return array_column($rows, 'name', 'id');
}

/**
 * @param non-empty-list<array{id: int, name: string}|null> $rows
 *
 * @return non-empty-list<string>
 */
function array_column_of_null_rows_may_be_empty(array $rows): array
{
    // @mago-expect analysis:invalid-return-statement
    return array_column($rows, 'name');
}
