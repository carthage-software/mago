<?php

declare(strict_types=1);

/** @param int<0, 255> $value */
function large_int_mask_takes_byte(int $value): void
{
    echo $value;
}

/** @param int-mask<1, 2, 4, 8, 16, 32, 64, 128> $mask */
function large_int_mask(int $mask): void
{
    large_int_mask_takes_byte($mask);
}

/** @param int-mask<1, 2, 4, 8, 16, 32, 64, 128> $mask */
function large_int_mask_rejects_int(int $mask, int $value): void
{
    echo $mask;

    // @mago-expect analysis:possibly-invalid-argument
    large_int_mask($value);
}
