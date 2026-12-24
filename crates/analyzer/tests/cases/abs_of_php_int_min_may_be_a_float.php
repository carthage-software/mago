<?php

declare(strict_types=1);

/** @param int<-9223372036854775808, 5> $i */
function abs_of_php_int_min(int $i): int
{
    $absolute = abs($i);
    if (is_float($absolute)) {
        return 0;
    }

    return $absolute;
}

/** @param int<-10, 5> $i */
function abs_of_small_range(int $i): int
{
    return abs($i);
}
