<?php

declare(strict_types=1);

final class FilteredItem {}

/**
 * @template K of array-key
 * @template V
 *
 * @param array<K, V> $array
 * @param (callable(V): bool)|(callable(K): bool) $callback
 *
 * @return array<K, V>
 */
function filtered_pick(array $array, callable $callback): array
{
    return $array;
}

/**
 * @param list<string> $names
 * @param callable(string): bool $matches
 *
 * @return array<int, string>
 */
function filtered_names(array $names, callable $matches): array
{
    return array_filter($names, $matches);
}

/**
 * @param list<FilteredItem> $items
 * @param callable(FilteredItem): bool $matches
 *
 * @return array<int, FilteredItem>
 */
function filtered_items(array $items, callable $matches): array
{
    return array_filter($items, $matches);
}

/**
 * @param list<string> $names
 * @param callable(string): bool $matches
 *
 * @return array<int, string>
 */
function filtered_picked_names(array $names, callable $matches): array
{
    return filtered_pick($names, $matches);
}
