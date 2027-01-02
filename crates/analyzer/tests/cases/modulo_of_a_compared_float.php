<?php

declare(strict_types=1);

function last_digit(int|float $number): int
{
    if ($number > 9) {
        return $number % 10;
    }

    return 0;
}

function last_digit_of_infinity(bool $flag): int
{
    $number = $flag ? INF : 5;

    return $number % 10; // @mago-expect analysis:implicit-float-to-int-cast
}

function last_digit_of_a_fraction(): int
{
    return 1.5 % 10; // @mago-expect analysis:implicit-float-to-int-cast
}
