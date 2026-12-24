<?php

declare(strict_types=1);

/** @param list<string> $names */
function first_number(array $names): string
{
    $rows = array_map(null, $names, [1, 2]);
    $first = $rows[0][1] ?? 0;
    if ($first === 1) {
        return 'one';
    }

    return 'other';
}

/**
 * @param list<int>|list<string> $values
 *
 * @return non-empty-list<list{int|string|null, true|null}>
 */
function zip_union(array $values): array
{
    return array_map(null, $values, [true]);
}

/**
 * @param array{a: int, b: string} $shape
 * @param list<float> $floats
 *
 * @return non-empty-list<list{int|string|null, float|null}>
 */
function zip_shape(array $shape, array $floats): array
{
    return array_map(null, $shape, $floats);
}
