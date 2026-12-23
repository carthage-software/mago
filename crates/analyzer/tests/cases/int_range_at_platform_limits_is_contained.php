<?php

declare(strict_types=1);

/**
 * @param 0|9223372036854775807 $value
 */
function int_range_limit_takes_max(int $value): int
{
    return $value;
}

/**
 * @param 9223372036854775806|9223372036854775807 $value
 */
function int_range_limit_takes_top_two(int $value): int
{
    return $value;
}

/**
 * @param 0|-9223372036854775808 $value
 */
function int_range_limit_takes_min(int $value): int
{
    return $value;
}

/**
 * @param int<9223372036854775807, max> $at_max
 * @param int<9223372036854775806, 9223372036854775807> $top_two
 * @param int<min, -9223372036854775808> $at_min
 * @param int<5, max> $wide
 */
function int_range_limit_give(int $at_max, int $top_two, int $at_min, int $wide): void
{
    int_range_limit_takes_max($at_max);
    int_range_limit_takes_top_two($top_two);
    int_range_limit_takes_min($at_min);
    // @mago-expect analysis:possibly-invalid-argument
    int_range_limit_takes_max($wide);
}
