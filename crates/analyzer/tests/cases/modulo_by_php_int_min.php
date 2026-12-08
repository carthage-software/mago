<?php

declare(strict_types=1);

/** @return int<-9223372036854775807, max> */
function int_modulo_php_int_min(int $i): int
{
    return $i % PHP_INT_MIN;
}

/**
 * @param negative-int $i
 *
 * @return int<-9223372036854775807, 0>
 */
function negative_int_modulo_php_int_min(int $i): int
{
    return $i % PHP_INT_MIN;
}

/**
 * @param int<1, 5> $i
 *
 * @return int<0, 5>
 */
function int_range_modulo_php_int_min(int $i): int
{
    return $i % PHP_INT_MIN;
}
