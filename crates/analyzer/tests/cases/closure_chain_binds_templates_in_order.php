<?php

declare(strict_types=1);

/**
 * @template T1
 * @template T2
 * @template T3
 *
 * @param Closure(T2): T3 $second
 * @param Closure(T1): T2 $first
 * @param list<T1> $items
 *
 * @return list<T3>
 */
function chain_map_twice(Closure $second, Closure $first, array $items): array
{
    $result = [];
    foreach ($items as $item) {
        $result[] = $second($first($item));
    }

    return $result;
}

/**
 * @param list<array{a: string, b: int}> $input
 *
 * @return list<int>
 */
function chain_mapped(array $input): array
{
    return chain_map_twice(fn($in) => $in + 3, fn($in) => $in['b'], $input);
}
