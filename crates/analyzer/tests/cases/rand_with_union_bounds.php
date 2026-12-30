<?php

declare(strict_types=1);

/**
 * @param 1|2 $min
 * @param int<3, 5>|int<10, 20> $max
 *
 * @return int<1, 20>
 */
function rand_with_union_bounds(int $min, int $max): int
{
    return rand($min, $max);
}

/**
 * @param 1|2 $min
 * @param int<3, 5>|int<10, 20> $max
 *
 * @return int<1, 20>
 *
 * @throws Random\RandomException
 */
function random_int_with_union_bounds(int $min, int $max): int
{
    return random_int($min, $max);
}

/**
 * @param 1|10 $min
 *
 * @return int<1, 10>
 */
function rand_with_bounds_that_may_cross(int $min): int
{
    return rand($min, 5);
}
