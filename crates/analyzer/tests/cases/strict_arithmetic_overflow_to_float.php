<?php

declare(strict_types=1);

/** @return int|finite-float */
function add_one(int $value): int|float
{
    return $value + 1;
}

/** @return int */
function add_one_as_int(int $value): int
{
    // @mago-expect analysis:invalid-return-statement
    return $value + 1;
}

/**
 * @param int<0, 100> $small
 * @return int<1, 101>
 */
function bounded_add(int $small): int
{
    return $small + 1;
}

/** @param int<0, max> $value */
function non_negative_minus_one(int $value): int
{
    return $value - 1;
}

/** @return int|float */
function square(int $value): int|float
{
    return $value ** 2;
}

/** @return 9223372036854775808.0|2147483648 */
function past_the_maximum(): int|float
{
    return PHP_INT_MAX + 1;
}

/** @return int|9223372036854775808.0 */
function increment(int $value): int|float
{
    $value++;

    return $value;
}

/** @return int|9223372036854775808.0 */
function negate(int $value): int|float
{
    return -$value;
}

/** @return non-negative-int|9223372036854775808.0 */
function absolute(int $value): int|float
{
    return abs($value);
}

/**
 * @param int<-5, 5> $value
 * @return int<0, 5>
 */
function bounded_absolute(int $value): int
{
    return abs($value);
}
