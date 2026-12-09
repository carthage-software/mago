<?php

declare(strict_types=1);

/**
 * @param array<int, int> $general
 * @param array{0: int, name?: int} $shape
 *
 * @return array<int, int>
 */
function shape_intersection_respects_general_array_keys(array $general, array $shape): array
{
    if ($general === $shape) {
        return $shape;
    }

    return $general;
}
