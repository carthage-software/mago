<?php

declare(strict_types=1);

/**
 * @return '0'|'-0'
 */
function zero_float_as_string(float $value): string
{
    if ($value === 0.0) {
        return (string) $value;
    }

    return '0';
}

/**
 * @return '0'|'-0'
 */
function zero_float_concatenated(float $value): string
{
    if ($value === 0.0) {
        return '' . $value;
    }

    return '0';
}

function zero_float_power(float $value): float
{
    if ($value === 0.0) {
        $power = $value ** -1;
        if ($power === -INF) {
            return -1.0;
        }
    }

    return 1.0;
}
