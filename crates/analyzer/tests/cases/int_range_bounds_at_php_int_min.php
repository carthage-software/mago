<?php

declare(strict_types=1);

/** @param int<-9223372036854775808, 5> $i */
function int_range_from_php_int_min(int $i): int
{
    $t = -$i;
    if (is_float($t)) {
        return 0;
    }

    return $t;
}

/** @param int<min, -9223372036854775808> $i */
function int_range_only_php_int_min(int $i): float
{
    return -$i;
}

/** @param int<0, 99999999999999999999> $i */
function int_range_bound_past_int_max(int $i): int
{
    return $i;
}
