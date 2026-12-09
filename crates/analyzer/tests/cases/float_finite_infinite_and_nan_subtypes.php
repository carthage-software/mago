<?php

declare(strict_types=1);

/** @return finite-float */
function finite_or_zero(float $value): float
{
    if (is_finite($value)) {
        return $value;
    }

    return 0.0;
}

/** @return infinite-float|nan-float */
function not_finite(float $value): float
{
    if (is_finite($value)) {
        return INF;
    }

    return $value;
}

/** @return nan-float */
function only_nan(float $value): float
{
    if (is_nan($value)) {
        return $value;
    }

    return NAN;
}

/** @return finite-float */
function neither_nan_nor_infinite(float $value): float
{
    if (is_nan($value) || is_infinite($value)) {
        return 0.0;
    }

    return $value;
}

/** @return positive-infinite-float */
function positive_infinity(float $value): float
{
    if ($value === INF) {
        return $value;
    }

    return INF;
}

/** @return finite-float|negative-infinite-float|nan-float */
function without_positive_infinity(float $value): float
{
    if ($value === INF) {
        return -INF;
    }

    return $value;
}

/** @return finite-float|int */
function finite_number(int|float $value): int|float
{
    if (is_finite($value)) {
        return $value;
    }

    return 0;
}

/** @return numeric-string */
function finite_to_string(int|float $value): string
{
    if (is_int($value) || is_finite($value)) {
        return (string) $value;
    }

    return '0';
}

/** @return numeric-string */
function any_float_to_string(float $value): string
{
    // @mago-expect analysis:invalid-return-statement
    return (string) $value;
}

/** @return finite-float */
function int_to_float(int $value): float
{
    return (float) $value;
}

/** @return nan-float */
function infinity_minus_infinity(): float
{
    return INF - INF;
}

/** @param finite-float $value */
function takes_finite(float $value): void
{
}

function pass_finite(int $integer): void
{
    takes_finite($integer);
    takes_finite(1.5);
    // @mago-expect analysis:invalid-argument
    takes_finite(INF);
}

function identical_to_nan(float $value): bool
{
    // @mago-expect analysis:redundant-comparison,impossible-condition
    if ($value === NAN) {
        return true;
    }

    return false;
}

/** @return true */
function loosely_equal_to_nan(bool $value): bool
{
    if ($value == NAN) {
        return $value;
    }

    return true;
}
