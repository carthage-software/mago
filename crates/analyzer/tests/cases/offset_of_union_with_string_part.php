<?php

declare(strict_types=1);

function offset_of_int_or_string(int|string $value): mixed
{
    // @mago-expect analysis:possibly-invalid-array-access
    return $value[0];
}

/**
 * @template T of int|float
 *
 * @param T|string $value
 */
function offset_of_template_or_string($value): mixed
{
    // @mago-expect analysis:possibly-invalid-array-access(2)
    return $value[0];
}

function offset_of_number(int|float $value): mixed
{
    // @mago-expect analysis:invalid-array-access(2)
    return $value[0];
}
