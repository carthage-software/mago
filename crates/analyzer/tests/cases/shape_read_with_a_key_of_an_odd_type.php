<?php

declare(strict_types=1);

namespace ShapeReadWithAKeyOfAnOddType;

const NAMES = ['a' => 'x', 'b' => 'y'];

function checked(mixed $key): string
{
    if (is_scalar($key) && isset(NAMES[$key])) {
        return NAMES[$key];
    }

    return 'none';
}

/** @param scalar $key */
function guard($key): string
{
    if (!isset(NAMES[$key])) {
        return 'none';
    }

    return NAMES[$key];
}

function label(bool $active): string
{
    return [true => 'yes', false => 'no'][$active]; // @mago-expect analysis:invalid-array-index
}

/** @param array{5: 'yes', '': 'no'} $names */
function nullable(array $names, ?int $key): bool
{
    return $names[$key] === 'no'; // @mago-expect analysis:possibly-null-array-index
}
