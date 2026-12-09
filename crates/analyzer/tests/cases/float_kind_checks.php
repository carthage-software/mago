<?php

declare(strict_types=1);

/**
 * @param numeric-string $value
 */
function takes_numeric(string $value): string
{
    return $value;
}

function count_after_finite_check(int $count): int
{
    if (is_finite($count)) {
        echo 'finite';
    }

    return $count;
}

function count_after_nan_check(int $count): int
{
    if (is_nan($count)) {
        echo 'never';
    }

    return $count;
}

/**
 * @param finite-float|int $price
 */
function price(float|int $price): string
{
    if (is_float($price)) {
        return takes_numeric((string) $price);
    }

    return '0';
}

/**
 * @return nan-float
 */
function only_nan(float $value): float
{
    if (is_nan($value)) {
        return $value;
    }

    return NAN;
}

/**
 * @return negative-infinite-float|positive-infinite-float
 */
function only_infinite(float $value): float
{
    if (is_infinite($value)) {
        return $value;
    }

    return INF;
}
