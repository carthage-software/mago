<?php

declare(strict_types=1);

/**
 * @param int<0, 512> $bounded
 * @param int<2147483647, max> $from_maximum
 * @param int<min, -2147483648> $to_minimum
 * @param negative-int|int<2147483648, 4294967296> $partly_outside
 * @param int<2147483648, max> $above_maximum
 * @param int<min, -2147483649>|int<2147483648, max> $outside_both_ends
 */
function outside(
    int $depth,
    int $bounded,
    int $from_maximum,
    int $to_minimum,
    int $partly_outside,
    int $above_maximum,
    int $outside_both_ends,
): string|false {
    /** @mago-expect analysis:invalid-argument */
    $above = json_encode(1, 0, 2147483648);
    /** @mago-expect analysis:invalid-argument */
    $below = json_encode(1, depth: -2147483649);
    /** @mago-expect analysis:invalid-argument */
    $above_range = json_encode(1, 0, $above_maximum);
    /** @mago-expect analysis:invalid-argument */
    $both_ends = json_encode(1, 0, $outside_both_ends);

    return $above
        . $below
        . $above_range
        . $both_ends
        . json_encode(1, 0, $depth)
        . json_encode(1, 0, $from_maximum)
        . json_encode(1, 0, $to_minimum)
        . json_encode(1, 0, $partly_outside)
        . json_encode(1, 0, $bounded)
        . json_encode(1, 0, 2147483647)
        . json_encode(1, 0, -2147483648)
        . json_encode(1, 0, PHP_INT_MAX);
}

function nullable_depth(?int $depth): string|false
{
    /** @mago-expect analysis:possibly-null-argument */
    return json_encode(1, 0, $depth);
}
