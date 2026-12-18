<?php

declare(strict_types=1);

use MongoDB\BSON\Int64;

function mongodb_int64_with_int64(Int64 $a, Int64 $b): Int64|float
{
    return ($a + $b) - ($a * $b) + ($a / $b) + ($a ** $b) + (2 ** $a);
}

function mongodb_int64_modulo_bitwise_and_shifts(Int64 $a, int $b): Int64
{
    return (($a % $b) & ($a | 3) ^ (1 & $a)) << 2 >> 1;
}

function mongodb_int64_with_float(Int64 $a): float
{
    return ($a + 1.5) * ($a / 2.0) - (0.5 ** $a);
}

function mongodb_int64_modulo_float(Int64 $a): int
{
    return $a % 2.0;
}

/**
 * @param numeric-string $b
 */
function mongodb_int64_with_numeric_string(Int64 $a, string $b): int|float
{
    return $a + $b + ' 1e3 ';
}

function mongodb_int64_negative_exponent(Int64 $a): Int64|float
{
    return $a ** -1;
}

function mongodb_int64_unary(Int64 $a): Int64|float
{
    $b = -$a;
    $b++;

    return $b;
}

function mongodb_int64_bitwise_not(Int64 $a): Int64
{
    return ~$a;
}

function mongodb_int64_comparisons(Int64 $a): bool
{
    return $a < 2 || $a >= 1.5 || ($a <=> 3) === 0;
}

function mongodb_int64_rejects_negative_shift(Int64 $a): mixed
{
    /** @mago-expect analysis:invalid-operand */
    return $a << -1;
}

function mongodb_int64_rejects_non_numeric_string(Int64 $a): mixed
{
    /** @mago-expect analysis:invalid-operand */
    return $a + 'abc';
}
