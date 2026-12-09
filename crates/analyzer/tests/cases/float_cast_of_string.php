<?php

declare(strict_types=1);

function parse_price(string $raw): float
{
    return (float) $raw;
}

function parse_quantity(string $raw): int
{
    return (int) $raw;
}

function always_zero(): float
{
    // @mago-expect analysis:invalid-type-cast
    return (float) 'abc';
}
