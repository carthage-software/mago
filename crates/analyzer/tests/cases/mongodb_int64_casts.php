<?php

declare(strict_types=1);

use MongoDB\BSON\Int64;

function mongodb_int64_to_int(Int64 $value): string
{
    return (int) $value === 0 ? 'zero' : 'non-zero';
}

function mongodb_int64_to_float(Int64 $value): float
{
    return (float) $value / 2;
}
