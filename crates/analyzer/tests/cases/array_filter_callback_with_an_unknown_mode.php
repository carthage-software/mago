<?php

declare(strict_types=1);

/**
 * @param array<string, int> $map
 * @param 1|2 $both_or_key
 */
function unknown_mode(array $map, int $mode, int $both_or_key): void
{
    array_filter($map, fn(int $value, string $key): bool => $key !== 'a', $mode);
    array_filter($map, fn(int $value, string $key): bool => $key !== 'a', $both_or_key);
    array_filter(array: $map, mode: ARRAY_FILTER_USE_KEY, callback: fn(string $key): bool => $key !== 'a');
    array_filter($map, fn(string $key): bool => $key !== 'a', ...[ARRAY_FILTER_USE_KEY]);
}
