<?php

declare(strict_types=1);

/**
 * @param list<array{key?: string, value: string}> $rows
 *
 * @return array<int|string, string>
 */
function array_column_optional_index(array $rows): array
{
    return array_column($rows, 'value', 'key');
}

/**
 * @param list<array{key?: string, value: string}> $rows
 *
 * @return array<string, string>
 */
function array_column_optional_index_as_strings(array $rows): array
{
    // @mago-expect analysis:invalid-return-statement
    return array_column($rows, 'value', 'key');
}
