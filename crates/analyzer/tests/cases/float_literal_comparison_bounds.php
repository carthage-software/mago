<?php

declare(strict_types=1);

function gross(?float $price): float
{
    // @mago-expect analysis:possibly-null-operand
    if ($price > 0.0) {
        return $price * 1.2;
    }

    return 0.0;
}

function min_charge(?float $price): float
{
    // @mago-expect analysis:possibly-null-operand
    if ($price >= 0.01) {
        return $price;
    }

    return 0.0;
}

/**
 * @return positive-int
 */
function doubled(int $n): int
{
    if ($n > 0.5) {
        return $n;
    }

    return 1;
}

/**
 * @return int<2, max>
 */
function at_least_two(int $n): int
{
    if ($n >= 1.5) {
        return $n;
    }

    return 2;
}

/**
 * @return int<min, 100>|null
 */
function at_most_hundred(?int $n): ?int
{
    // @mago-expect analysis:possibly-null-operand
    if ($n <= 100.0) {
        return $n;
    }

    return 100;
}

/**
 * @return int<min, -1>|null
 */
function below_half(?int $n): ?int
{
    // @mago-expect analysis:possibly-null-operand
    if ($n < -0.5) {
        // @mago-expect analysis:invalid-return-statement
        return $n;
    }

    return null;
}

function mixed_literals(bool $b): float|int
{
    $x = $b ? 0.3 : 5;
    if ($x > 0.5) {
        return $x;
    }

    return $x;
}
