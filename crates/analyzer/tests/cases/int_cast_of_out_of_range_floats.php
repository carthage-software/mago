<?php

declare(strict_types=1);

/**
 * @return int(7766279631452241920)
 */
function wrapped(): int
{
    return (int) 1e20;
}

/**
 * @return int(0)
 */
function infinity(): int
{
    return (int) INF;
}

/**
 * @return int(0)
 */
function not_a_number(): int
{
    return (int) NAN;
}
