<?php

declare(strict_types=1);

function round_mode_is_a_rounding_mode(float $value): float
{
    return round($value, 2, PHP_ROUND_HALF_EVEN) + round($value, 2, RoundingMode::HalfEven);
}

function round_mode_zero_is_rejected(float $value): float
{
    return round($value, 2, 0); // @mago-expect analysis:invalid-argument
}

function round_mode_out_of_range_is_rejected(float $value): float
{
    return round($value, 2, 5); // @mago-expect analysis:invalid-argument
}
