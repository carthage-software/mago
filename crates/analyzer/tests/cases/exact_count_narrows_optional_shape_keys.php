<?php

declare(strict_types=1);

/**
 * @param array{a: int, b?: int} $shape
 */
function exact_count_requires_all_keys(array $shape): int
{
    if (count($shape) === 2) {
        return $shape['b'];
    }

    return 0;
}

/**
 * @param array{a: int, b?: int, c?: string} $shape
 *
 * @return array{a: int}
 */
function exact_count_drops_optional_keys(array $shape): array
{
    if (count($shape) === 1) {
        return $shape;
    }

    return ['a' => 0];
}
