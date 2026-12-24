<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T $condition
 *
 * @return ($condition is non-empty-mixed ? never : T)
 *
 * @throws RuntimeException
 */
function throw_when_truthy(mixed $condition): mixed
{
    if ($condition) {
        throw new RuntimeException();
    }

    return $condition;
}

/**
 * @throws RuntimeException
 */
function throw_when_truthy_on_bool(bool $flag): int
{
    throw_when_truthy($flag);

    return 1;
}
