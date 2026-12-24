<?php

declare(strict_types=1);

/**
 * @param numeric-string $n
 */
function takes_numeric(string $n): string
{
    return $n;
}

/**
 * @param finite-float $price
 */
function cents(float $price, int $count): string
{
    return takes_numeric((string) round($price, 2)) . takes_numeric((string) floor($count));
}

/**
 * @return float(1.0)
 */
function folded_floor(): float
{
    return floor(1.5);
}

/**
 * @return float(-2.0)
 */
function folded_ceil(): float
{
    return ceil(-2.5);
}

/**
 * @return float(5.0)
 */
function rounded_int(): float
{
    return round(5);
}

/**
 * @return positive-infinite-float
 */
function rounded_infinity(): float
{
    return floor(INF);
}

/**
 * @param finite-float $value
 *
 * @return finite-float
 */
function distance(float $value): float
{
    return abs($value);
}

/**
 * @return finite-float|nan-float|positive-infinite-float
 */
function magnitude(float $value): float
{
    return abs($value);
}

/**
 * @return float(1.5)
 */
function folded_abs(): float
{
    return abs(-1.5);
}

/**
 * @return positive-infinite-float
 */
function absolute_infinity(): float
{
    return abs(-INF);
}
