<?php

declare(strict_types=1);

/**
 * @param int<-9223372036854775808, 9223372036854775807> $i
 */
function int_range_of_every_int_take(int $i): void
{
    echo $i;
}

/**
 * @param int<-9223372036854775808, 10> $i
 */
function int_range_of_every_int_take_upto(int $i): void
{
    echo $i;
}

/**
 * @param int<min, 4> $j
 */
function int_range_of_every_int(int $i, int $j): void
{
    int_range_of_every_int_take($i);
    int_range_of_every_int_take_upto($j);
}
