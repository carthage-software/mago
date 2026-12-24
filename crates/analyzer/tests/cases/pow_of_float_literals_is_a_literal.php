<?php

declare(strict_types=1);

/** @return 8.0 */
function pow_with_float_exponent(): float
{
    return pow(2, 3.0);
}

/** @return 6.25 */
function pow_with_float_base(): float
{
    return pow(2.5, 2);
}
