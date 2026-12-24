<?php

declare(strict_types=1);

const CONSTANT_ARITHMETIC_BITS = PHP_INT_SIZE * 8;
const CONSTANT_ARITHMETIC_REMAINDER = 7 % 2.0;
const CONSTANT_ARITHMETIC_MIN_REMAINDER = (-9223372036854775807 - 1) % -1;
const CONSTANT_ARITHMETIC_MIN_DIVIDED = (-9223372036854775807 - 1) / -1;

function constant_arithmetic_bits(): int
{
    return CONSTANT_ARITHMETIC_BITS;
}

function constant_arithmetic_remainder(): int
{
    return CONSTANT_ARITHMETIC_REMAINDER;
}

/** @return 0 */
function constant_arithmetic_min_remainder(): int
{
    return CONSTANT_ARITHMETIC_MIN_REMAINDER;
}

function constant_arithmetic_min_divided(): float|int
{
    return CONSTANT_ARITHMETIC_MIN_DIVIDED;
}
