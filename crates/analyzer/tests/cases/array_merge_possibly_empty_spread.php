<?php

declare(strict_types=1);

/**
 * @param array{a: int} $shape
 * @param list<array{c: bool}> $rows
 */
function merged_flag(array $shape, array $rows): bool
{
    $merged = array_merge($shape, ...$rows);

    return $merged['c'] ?? false;
}

/**
 * @param array{a: int} $shape
 * @param list<array{a: int}> $rows
 */
function kept_key(array $shape, array $rows): int
{
    return array_merge($shape, ...$rows)['a'];
}
