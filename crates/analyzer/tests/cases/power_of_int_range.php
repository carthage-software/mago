<?php

declare(strict_types=1);

/**
 * @param int<0, 5> $small
 *
 * @return int<0, 25>
 */
function square_small(int $small): int
{
    return $small ** 2;
}

/**
 * @param int<-3, 3> $signed
 *
 * @return int<0, 9>
 */
function square_signed(int $signed): int
{
    return $signed ** 2;
}

/**
 * @param int<-4, -2> $negative
 *
 * @return int<-64, -8>
 */
function cube_negative(int $negative): int
{
    return $negative ** 3;
}

/** @return non-negative-int */
function square_any(int $any): int
{
    return $any ** 2;
}

/** @return 1 */
function zeroth(int $any): int
{
    return $any ** 0;
}
