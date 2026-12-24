<?php

declare(strict_types=1);

/**
 * @param finite-float $price
 *
 * @return finite-float
 */
function with_fee(float $price, int $fee): float
{
    return $price + $fee;
}

/**
 * @param finite-float $total
 *
 * @return finite-float
 */
function average(float $total, int $count): float
{
    return $total / $count;
}

/**
 * @return finite-float
 */
function half(int $value): float
{
    return $value * 0.5;
}

/**
 * @return finite-float|int
 */
function ratio(int $a, int $b): float|int
{
    return $a / $b;
}

/**
 * @param finite-float $a
 * @param finite-float $b
 *
 * @return finite-float|negative-infinite-float|positive-infinite-float
 */
function product(float $a, float $b): float
{
    return $a * $b;
}

/**
 * @param finite-float $a
 *
 * @return finite-float
 */
function square(float $a): float
{
    // @mago-expect analysis:invalid-return-statement
    return $a ** 2;
}
