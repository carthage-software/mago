<?php

declare(strict_types=1);

/**
 * @return list<float>
 */
function range_float_step_too_large_for_an_int(): array
{
    return range(PHP_INT_MIN, PHP_INT_MAX, 1e19);
}

/**
 * @return list<int>
 */
function range_float_step_with_a_union_bound(int|float $start): array
{
    $ints = [];
    foreach (range($start, 3, 1.0) as $value) {
        if (is_int($value)) {
            $ints[] = $value;
        }
    }

    return $ints;
}
