<?php

declare(strict_types=1);

/**
 * @param int<-10, 10> $_value
 */
function intdiv_crossing_zero_take(int $_value): void
{
}

/**
 * @param int<2, 20> $_value
 */
function intdiv_from_zero_take(int $_value): void
{
}

/**
 * @param int<-10, 10> $dividend
 * @param int<-3, 3> $divisor
 * @param int<10, 20> $positive
 * @param int<0, 4> $from_zero
 *
 * @throws DivisionByZeroError
 * @throws ArithmeticError
 */
function intdiv_divisor_crossing_zero(int $dividend, int $divisor, int $positive, int $from_zero): void
{
    intdiv_crossing_zero_take(intdiv($dividend, $divisor));
    intdiv_from_zero_take(intdiv($positive, $from_zero));
}
