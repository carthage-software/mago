<?php

declare(strict_types=1);

/** @param non-zero-int|truthy-string $value */
function boolval_takes_truthy(int|string $value): void
{
    echo $value;
}

/** @param 0|''|'0' $value */
function boolval_takes_falsy(int|string $value): void
{
    echo $value;
}

function boolval_narrows(int|string $value): void
{
    if (boolval($value)) {
        boolval_takes_truthy($value);
    }

    if (!boolval($value)) {
        boolval_takes_falsy($value);
    }
}
