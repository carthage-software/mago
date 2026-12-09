<?php

declare(strict_types=1);

final class Powers
{
    public const FIVE = 5 ** 33;
}

/**
 * @return float(1.1641532182693482e23)
 */
function five(): float
{
    return 5 ** 33;
}

/**
 * @return float(1.1641532182693482e23)
 */
function five_constant(): float
{
    return Powers::FIVE;
}

/**
 * @return float(1.1641532182693482e23)
 */
function five_function(): float
{
    return pow(5, 33);
}
