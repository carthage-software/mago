<?php

declare(strict_types=1);

/**
 * @template T of int
 *
 * @param T $value
 *
 * @return T
 */
function int_cast_of_int_template(int $value): int
{
    return (int) $value;
}
