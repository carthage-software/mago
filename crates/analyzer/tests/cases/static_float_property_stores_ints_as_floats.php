<?php

declare(strict_types=1);

final class StaticFloatTotals
{
    public static float $sum = 0.0;
}

function static_float_property_stores_ints_as_floats(int $value): string
{
    StaticFloatTotals::$sum = $value;

    return StaticFloatTotals::$sum === 1.0 ? 'one' : 'other';
}
