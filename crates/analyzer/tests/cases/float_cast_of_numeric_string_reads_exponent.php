<?php

declare(strict_types=1);

/** @return 1000.0 */
function float_cast_exponent(): float
{
    return (float) '1e3';
}

/** @return 12.0 */
function float_cast_leading_space(): float
{
    return (float) ' 12';
}

function float_cast_not_numeric(): float
{
    return (float) 'abc';
}
