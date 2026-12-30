<?php

declare(strict_types=1);

namespace DecimalIntStringKeysInReads;

/**
 * @param array<string, int> $names
 * @param array<non-empty-string, int> $non_empty
 * @param array<int, int> $ids
 * @param array<non-decimal-int-string, int> $words
 */
function read(array $names, array $non_empty, array $ids, array $words, int $id, string $word): int
{
    $key = (string) $id;

    \Mago\confirm($key, 'decimal-int-string');

    $lower = strtolower("{$word}!");

    return (
        ($names[$key] ?? 0)
        + $names[$key]
        + $non_empty[$key]
        + $ids[$key]
        + $words[$word]
        + $words[$lower]
        + $words[$key] // @mago-expect analysis:mismatched-array-index
    );
}
