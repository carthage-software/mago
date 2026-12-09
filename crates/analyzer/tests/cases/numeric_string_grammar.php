<?php

declare(strict_types=1);

/**
 * @param numeric-string $value
 */
function takes_numeric(string $value): string
{
    return $value;
}

function zero_mantissa(): string
{
    return takes_numeric('0e5');
}

function magic_hash(): bool
{
    // @mago-expect analysis:redundant-comparison
    return '0e462097431906509019562988736854' == '0';
}

/**
 * @return float(1.5)
 */
function vertical_tab(): float
{
    return (float) "\v1.5";
}

function infinity(): string
{
    // @mago-expect analysis:possibly-invalid-argument
    return takes_numeric('INF');
}
