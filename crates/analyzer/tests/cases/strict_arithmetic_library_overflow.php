<?php

declare(strict_types=1);

/**
 * @param list<int> $amounts
 */
function total(array $amounts): int
{
    $sum = array_sum($amounts);
    if (is_float($sum)) {
        return PHP_INT_MAX;
    }

    return $sum;
}

/**
 * @param list<int<0, 255>> $bytes
 */
function checksum(array $bytes): int
{
    return array_sum($bytes);
}

/**
 * @param list<int> $factors
 */
function product(array $factors): int
{
    // @mago-expect analysis:invalid-return-statement
    return array_product($factors);
}

function square(int $i): int
{
    $square = pow($i, 2);
    if (is_float($square)) {
        return PHP_INT_MAX;
    }

    return $square;
}

/**
 * @param int<0, 10> $i
 */
function small_square(int $i): int
{
    return pow($i, 2);
}
