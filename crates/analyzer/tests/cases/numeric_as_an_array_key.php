<?php

declare(strict_types=1);

namespace NumericAsAnArrayKey;

/**
 * @param array{a: 1, 5: 2} $shape
 * @param array<array-key, string> $names
 * @param numeric $key
 */
function read(array $shape, array $names, $key): string
{
    return ($names[$key] ?? '') . ($shape[$key] ?? 0);
}

/**
 * @param numeric $key
 *
 * @return array<array-key, int>
 */
function write($key): array
{
    $counts = [$key => 1];
    $counts[$key] = 2;

    return $counts;
}
