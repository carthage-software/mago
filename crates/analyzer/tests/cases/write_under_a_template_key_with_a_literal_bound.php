<?php

declare(strict_types=1);

/**
 * @template T of 'a'
 *
 * @param T $key
 *
 * @return array{a: 3, b: 2}
 */
function single_literal(string $key): array
{
    $array = ['a' => 1, 'b' => 2];
    $array[$key] = 3;

    return $array;
}

/**
 * @template T of 'a'|'b'
 *
 * @param T $key
 *
 * @return array{a: 1|3, b: 2|3}
 */
function literal_union(string $key): array
{
    $array = ['a' => 1, 'b' => 2];
    $array[$key] = 3;

    return $array;
}

/**
 * @template T of 'a'|'b'
 * @template U of T
 *
 * @param U $key
 *
 * @return array{a: 1|3, b: 2|3}
 */
function nested_bound(string $key): array
{
    $array = ['a' => 1, 'b' => 2];
    $array[$key] = 3;

    return $array;
}
