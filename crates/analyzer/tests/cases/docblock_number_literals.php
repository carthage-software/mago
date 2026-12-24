<?php

declare(strict_types=1);

/**
 * @param negative-int $value
 */
function docblock_number_literals_take_negative(int $value): void
{
}

/**
 * @param -9223372036854775808 $value
 */
function docblock_number_literals_min_int(int $value): void
{
    docblock_number_literals_take_negative($value);
}

/**
 * @return 9223372036854775808
 */
function docblock_number_literals_overflow(): float
{
    return 9223372036854775808;
}

/**
 * @return 5.
 */
function docblock_number_literals_trailing_dot(): float
{
    return 5.0;
}
