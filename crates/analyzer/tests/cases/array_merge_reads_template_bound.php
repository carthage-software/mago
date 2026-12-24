<?php

declare(strict_types=1);

/**
 * @template T of list<int>
 * @param T $a
 * @param T $b
 * @return list<int>
 */
function bound_merged(array $a, array $b): array
{
    return array_merge($a, $b);
}

/**
 * @template T of list<list<int>>
 * @param T $lists
 * @return list<int>
 */
function bound_unpacked(array $lists): array
{
    return array_merge(...$lists);
}

/**
 * @template T of array{a: int, b: string}
 * @param T $arr
 * @return array{a: int, b: string}
 */
function bound_replaced(array $arr): array
{
    return array_replace($arr, ['b' => 'x']);
}

/**
 * @template T of list<int>
 * @param T $a
 * @return list<int>
 */
function bound_replaced_list(array $a): array
{
    return array_replace($a, [1, 2]);
}
