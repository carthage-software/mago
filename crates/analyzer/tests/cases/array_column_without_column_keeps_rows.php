<?php

declare(strict_types=1);

/**
 * @param list{array{}, array{a: 1}} $rows
 */
function array_column_without_column_takes_rows(array $rows): void
{
    echo count($rows);
}

/**
 * @param list<array{id: int}> $rows
 */
function array_column_without_column_takes_list(array $rows): void
{
    echo count($rows);
}

/**
 * @param array<string, array{id: int}> $rows
 */
function array_column_without_column_keeps_rows(array $rows): void
{
    array_column_without_column_takes_rows(array_column([[], ['a' => 1]], null));
    array_column_without_column_takes_list(array_column($rows, null));
}
