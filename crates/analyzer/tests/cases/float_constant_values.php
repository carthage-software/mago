<?php

declare(strict_types=1);

final class Rates
{
    public const VAT = 0.2;
    public const FLOOR = -1.5;
    public const HALF = 7 / 2;
    public const CENTS = 1.2 * 100;
    public const NOPE = INF - INF;
}

/**
 * @return float(0.2)
 */
function vat(): float
{
    return Rates::VAT;
}

/**
 * @return float(-1.5)
 */
function floor_rate(): float
{
    return Rates::FLOOR;
}

/**
 * @return float(3.5)
 */
function half(): float
{
    return Rates::HALF;
}

/**
 * @return float(120.0)
 */
function cents(): float
{
    return Rates::CENTS;
}

/**
 * @return nan-float
 */
function nope(): float
{
    return Rates::NOPE;
}

/**
 * @return float(3.141592653589793)
 */
function pi_value(): float
{
    return M_PI;
}

/**
 * @return float(2.220446049250313e-16)
 */
function epsilon(): float
{
    return PHP_FLOAT_EPSILON;
}
