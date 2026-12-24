<?php

declare(strict_types=1);

/** @param int|array{retry_in: int} $foo */
function isset_offset_of_int_or_shape($foo): int
{
    if (isset($foo['retry_in'])) {
        return $foo['retry_in'];
    }

    return $foo;
}

/** @param bool|array{retry_in: int} $foo */
function isset_offset_of_bool_or_shape($foo): bool
{
    if (!isset($foo['retry_in'])) {
        return $foo;
    }

    return true;
}

/** @param int|array{retry_in: int} $foo */
function null_coalesce_offset_of_int_or_shape($foo): int
{
    return $foo['retry_in'] ?? 0;
}
