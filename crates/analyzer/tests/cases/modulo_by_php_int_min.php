<?php

declare(strict_types=1);

function wrap(int $value): int
{
    return $value % PHP_INT_MIN;
}

/** @param int<min, 0> $value */
function wrap_non_positive(int $value): int
{
    return $value % PHP_INT_MIN;
}

/** @param int<-10, 10> $value */
function wrap_small(int $value): int
{
    return $value % PHP_INT_MIN;
}

/** @return int<-7, 7> */
function wrap_by_seven(int $value): int
{
    return $value % 7;
}
