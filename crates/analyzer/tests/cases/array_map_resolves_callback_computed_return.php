<?php

/**
 * @template T of array
 *
 * @param T $arr
 *
 * @return list<key-of<T>>
 */
function keys_of(array $arr): array
{
    return array_keys($arr);
}

/**
 * @template T of array
 *
 * @param T $arr
 *
 * @return list<value-of<T>>
 */
function values_of(array $arr): array
{
    return array_values($arr);
}

/**
 * @param list<array<string, int>> $lists
 *
 * @return list<list<string>>
 */
function mapped_keys(array $lists): array
{
    return array_map(keys_of(...), $lists);
}

/**
 * @param array<string, array<string, int>> $lists
 *
 * @return array<string, list<int>>
 */
function mapped_values(array $lists): array
{
    return array_map(values_of(...), $lists);
}

/**
 * @param list<array<string, int>> $lists
 *
 * @return list<list<int>>
 */
function mapped_values_by_name(array $lists): array
{
    return array_map('values_of', $lists);
}
