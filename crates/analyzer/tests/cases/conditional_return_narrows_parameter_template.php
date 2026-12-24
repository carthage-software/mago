<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T $value
 *
 * @return ($value is false ? never : T)
 *
 * @throws RuntimeException
 */
function conditional_return_or_fail(mixed $value): mixed
{
    if ($value === false) {
        throw new RuntimeException('Failed.');
    }

    return $value;
}

/**
 * @return int|string|false
 */
function conditional_return_source(): int|string|false
{
    return 1;
}

/**
 * @throws RuntimeException
 */
function conditional_return_narrows_parameter_template(): int|string
{
    return conditional_return_or_fail(conditional_return_source());
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return ($value is null ? null : list<T>)
 */
function conditional_return_wrap(mixed $value): ?array
{
    return $value === null ? null : [$value];
}

/**
 * @return list<int>|null
 */
function conditional_return_wrap_nullable(?int $value): ?array
{
    return conditional_return_wrap($value);
}
