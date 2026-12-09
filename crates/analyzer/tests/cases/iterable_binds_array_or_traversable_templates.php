<?php

declare(strict_types=1);

/**
 * @template K
 * @template V
 *
 * @param Traversable<K, V>|array<K, V> $values
 *
 * @return array<K, V>
 */
function collect_values(Traversable|array $values): array
{
    return [];
}

/**
 * @param iterable<int, string> $items
 * @return array<int, string>
 */
function from_iterable(iterable $items): array
{
    return collect_values($items);
}

/**
 * @param array<string, int>|iterable<int, string> $items
 * @return array<int|string, int|string>
 */
function from_union(iterable $items): array
{
    iterator_to_array($items);

    return collect_values($items);
}
