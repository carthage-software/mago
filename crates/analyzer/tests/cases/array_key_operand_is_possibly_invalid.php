<?php

declare(strict_types=1);

/** @param array-key $key */
function array_key_operand(int|string $key): int
{
    // @mago-expect analysis:possibly-invalid-operand
    $sum = 1 + $key;
    // @mago-expect analysis:possibly-invalid-operand
    $mask = $key | 1;

    return $sum + $mask;
}
