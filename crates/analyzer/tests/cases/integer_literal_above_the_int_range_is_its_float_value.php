<?php

declare(strict_types=1);

const INTEGER_LITERAL_ABOVE_INT_MAX = 9223372036854775808;

/**
 * @return float
 */
function integer_literal_above_int_max(): float
{
    return INTEGER_LITERAL_ABOVE_INT_MAX;
}

function integer_literal_above_int_max_is_positive(): string
{
    if (INTEGER_LITERAL_ABOVE_INT_MAX < 0) {
        return 'negative';
    }

    return 'positive';
}

function huge_hex_literal_is_finite(): string
{
    // @mago-expect analysis:redundant-comparison,impossible-condition
    if (0x1000000000000000000000000000000000 === INF) {
        return 'infinite';
    }

    return 'finite';
}
