<?php

declare(strict_types=1);

/**
 * @param array<int, array{x: int}|int> $values
 */
function nested_arithmetic_offset_narrowing(array $values, int $index, int $step): int
{
    $total = 0;
    if (is_array($values[($index + 1) * 2])) {
        $total += $values[($index + 1) * 2]['x'];
    }

    if (is_array($values[$index * $step])) {
        $total += $values[$index * $step]['x'];
    }

    if (is_array($values[$index % $step])) {
        $total += $values[$index % $step]['x'];
    }

    if (is_array($values[2 * ($step - 1)])) {
        $step = $index + $step;
        // @mago-expect analysis:possibly-invalid-array-access
        $total += $values[2 * ($step - 1)]['x'];
    }

    return $total;
}
