<?php

declare(strict_types=1);

/**
 * @return int(0)
 */
function too_large(): int
{
    return (int) '1e999';
}

/**
 * @return int(9223372036854775807)
 */
function saturated(): int
{
    return (int) '1e20';
}

/**
 * @return finite-float
 */
function nullable(?int $count): float
{
    return (float) $count;
}
