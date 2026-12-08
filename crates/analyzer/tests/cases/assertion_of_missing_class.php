<?php

declare(strict_types=1);

final class Present
{
}

/**
 * @assert Missing $value
 *
 * @throws InvalidArgumentException
 */
// @mago-expect analysis:non-existent-class-like
function assert_missing(mixed $value): void
{
    if (!is_object($value)) {
        throw new InvalidArgumentException('Not an object.');
    }
}

/**
 * @psalm-assert-if-true Missing $value
 */
// @mago-expect analysis:non-existent-class-like
function is_missing(mixed $value): bool
{
    return is_object($value);
}

/**
 * @psalm-assert-if-true Present $value
 */
function is_present(mixed $value): bool
{
    return $value instanceof Present;
}
