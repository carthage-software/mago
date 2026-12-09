<?php

declare(strict_types=1);

/**
 * @return finite-float
 */
function as_float(int $value): float
{
    return floatval($value);
}

/**
 * @return int(1)
 */
function truncated(): int
{
    return intval(1.5);
}

/**
 * @return int(42)
 */
function parsed(): int
{
    return intval('42');
}

/**
 * @return false
 */
function zero_is_false(): bool
{
    return boolval(0.0);
}

/**
 * @return int(0)
 */
function infinity_is_zero(): int
{
    return intval(INF);
}

function hexadecimal(string $value): int
{
    return intval($value, 16);
}
