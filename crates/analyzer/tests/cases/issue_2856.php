<?php

declare(strict_types=1);

/**
 * @template T
 * @template R
 *
 * @param list<T> $list
 * @param (Closure(T): R) $function
 *
 * @return list<R>
 */
function map(array $list, Closure $function): array
{
    $result = [];
    foreach ($list as $value) {
        $result[] = $function($value);
    }

    return $result;
}

/**
 * @template Tk of array-key
 * @template Tv
 *
 * @param iterable<Tk, Tv|null> $iterable
 *
 * @return array<Tk, Tv>
 */
function filter_nulls(iterable $iterable): array
{
    $result = [];
    foreach ($iterable as $key => $value) {
        if (null !== $value) {
            $result[$key] = $value;
        }
    }

    return $result;
}

/**
 * @template Tk of array-key
 * @template Tv
 *
 * @param iterable<Tk, Tv> $iterable
 *
 * @return array<Tk, Tv>
 */
function to_array(iterable $iterable): array
{
    $result = [];
    foreach ($iterable as $key => $value) {
        $result[$key] = $value;
    }

    return $result;
}

/**
 * @template Tk of array-key
 * @template Tv
 *
 * @param array<Tk, Tv> $array
 *
 * @return array<Tk, Tv>
 */
function copy_array(array $array): array
{
    return $array;
}

/**
 * @param list<array<string, int>> $maps
 *
 * @return list<array<string, int>>
 */
function nested_iterable(array $maps): array
{
    return map($maps, to_array(...));
}

/**
 * @param list<array<string, int>> $maps
 *
 * @return list<array<string, int>>
 */
function nested_array(array $maps): array
{
    return map($maps, copy_array(...));
}

/**
 * @param list<array<string, int|null>> $maps
 *
 * @return list<array<string, int>>
 */
function nullable_values(array $maps): array
{
    return map($maps, filter_nulls(...));
}

/**
 * @param list<iterable<string, int>> $iterables
 *
 * @return list<array<string, int>>
 */
function iterable_input(array $iterables): array
{
    return map($iterables, to_array(...));
}

/**
 * @param list<array<string, int>> $maps
 *
 * @return list<array<string, string>>
 */
function mismatch(array $maps): array
{
    return map($maps, to_array(...));
}
