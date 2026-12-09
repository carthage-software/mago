<?php

declare(strict_types=1);

final class KeepPositive
{
    public function __invoke(int $value): bool
    {
        return $value > 0;
    }
}

/**
 * @param array<string, int> $map
 * @param list<string> $list
 */
function value_mode(array $map, array $list): void
{
    array_filter($map, fn(int $value): bool => $value > 0);
    array_filter($map, fn(int $value): bool => $value > 0, 0);
    // @mago-expect analysis:invalid-argument
    array_filter($list, fn(int $value): bool => $value > 0);
    // @mago-expect analysis:invalid-argument
    array_filter($map, fn(int $value, string $key): bool => $value > 0);
}

/**
 * @param array<string, int> $map
 * @param array<int, int> $numbers
 */
function key_mode(array $map, array $numbers): void
{
    array_filter($map, fn(string $key): bool => $key !== 'a', ARRAY_FILTER_USE_KEY);
    array_filter(array: $map, callback: fn(string $key): bool => $key !== 'a', mode: ARRAY_FILTER_USE_KEY);
    array_filter($numbers, fn(int $key): bool => $key > 1, ARRAY_FILTER_USE_KEY);
    // @mago-expect analysis:invalid-argument
    array_filter($map, fn(int $value): bool => $value > 0, ARRAY_FILTER_USE_KEY);
    // @mago-expect analysis:invalid-argument
    array_filter(array: $map, callback: fn(int $value): bool => $value > 0, mode: ARRAY_FILTER_USE_KEY);
    // @mago-expect analysis:possibly-invalid-argument
    array_filter($map, new KeepPositive(), ARRAY_FILTER_USE_KEY);
}

/** @param array<string, int> $map */
function both_mode(array $map): void
{
    array_filter($map, fn(int $value, string $key): bool => $key !== 'a', ARRAY_FILTER_USE_BOTH);
    array_filter($map, fn(int $value): bool => $value > 0, ARRAY_FILTER_USE_BOTH);
    // @mago-expect analysis:possibly-invalid-argument
    array_filter($map, 'is_int', ARRAY_FILTER_USE_BOTH);
}
