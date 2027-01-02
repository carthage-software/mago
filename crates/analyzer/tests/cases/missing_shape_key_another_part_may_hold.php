<?php

declare(strict_types=1);

namespace MissingShapeKeyAnotherPartMayHold;

use ArrayObject;

/** @param ArrayObject<string, int>|array{a: 1} $values */
function read(ArrayObject|array $values): ?int
{
    return $values['b']; // @mago-expect analysis:possibly-undefined-string-array-index
}

/** @param ArrayObject<string, int>|array{a: 1} $values */
function check(ArrayObject|array $values): bool
{
    return isset($values['b']);
}

/** @param ArrayObject<string, int>|array{a: 1} $values */
function fall_back(ArrayObject|array $values): int
{
    return $values['b'] ?? 0;
}

/** @param ArrayObject<string, int>|array{a: 1} $values */
function remove(ArrayObject|array $values): void
{
    unset($values['b']);
}

/** @param string|array{a: 1} $value */
function first(string|array $value): bool
{
    return isset($value[0]);
}
