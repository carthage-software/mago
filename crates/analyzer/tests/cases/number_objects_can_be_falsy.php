<?php

declare(strict_types=1);

use BcMath\Number;
use MongoDB\BSON\Int64;

function gmp_zero_is_falsy(GMP $value): string
{
    if ($value) {
        return 'non-zero';
    }

    return 'zero';
}

function bcmath_zero_is_falsy(Number $value): string
{
    return !$value ? 'zero' : 'non-zero';
}

function int64_zero_is_falsy(Int64 $value): string
{
    return (bool) $value ? 'non-zero' : 'zero';
}
