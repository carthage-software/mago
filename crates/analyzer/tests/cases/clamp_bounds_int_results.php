<?php

declare(strict_types=1);

/**
 * @param int<1, 10> $_value
 */
function clamp_take_one_to_ten(int $_value): void
{
}

/**
 * @param 10 $_value
 */
function clamp_take_ten(int $_value): void
{
}

/**
 * @param int<0, 20> $_value
 */
function clamp_take_zero_to_twenty(int $_value): void
{
}

/**
 * @param int<-5, 20> $range
 * @param positive-int $positive
 */
function clamp_bounds_int_results(int $value, int $range, int $positive): void
{
    clamp_take_one_to_ten(clamp($value, 1, 10));
    clamp_take_ten(clamp(15, 1, 10));
    clamp_take_zero_to_twenty(clamp($range, 0, $positive));
}
