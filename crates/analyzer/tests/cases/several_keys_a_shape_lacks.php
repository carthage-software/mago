<?php

declare(strict_types=1);

namespace SeveralKeysAShapeLacks;

/**
 * @param array{a: 1} $names
 * @param 'b'|'c' $key
 */
function missing(array $names, string $key): ?int
{
    return $names[$key]; // @mago-expect analysis:mismatched-array-index
}

/**
 * @param array{a: 1} $names
 * @param 'b'|'c' $key
 */
function fall_back(array $names, string $key): int
{
    return $names[$key] ?? 0; // @mago-expect analysis:redundant-null-coalesce
}

/** @param array{a: 1} $names */
function int_key(array $names, int $key): ?int
{
    return $names[$key]; // @mago-expect analysis:mismatched-array-index
}
