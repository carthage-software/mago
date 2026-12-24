<?php

declare(strict_types=1);

function division_of_small_int_ranges_take(int $n): void
{
    echo $n;
}

/**
 * @param int<1, 2> $two
 * @param int<-1, 1> $sign
 * @param int<1, 3> $three
 */
function division_of_small_int_ranges(int $two, int $sign, int $three): void
{
    division_of_small_int_ranges_take(16 / $two);
    division_of_small_int_ranges_take(3 / $sign);

    // @mago-expect analysis:possibly-invalid-argument
    division_of_small_int_ranges_take(16 / $three);
}
