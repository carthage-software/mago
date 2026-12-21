<?php

declare(strict_types=1);

/**
 * @param array<string, int> $_map
 */
function float_cast_accepts_string_keys(array $_map): void
{
}

/**
 * @return numeric-string|'INF'|'-INF'|'NAN'
 */
function float_cast_to_string(float $value): string
{
    return (string) $value;
}

function float_cast_as_key(float $value): void
{
    $map = [];
    $map[(string) $value] = 1;

    // @mago-expect analysis:possibly-invalid-argument
    float_cast_accepts_string_keys($map);
}
