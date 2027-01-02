<?php

declare(strict_types=1);

/**
 * @param array{5: int, name: int} $shape
 *
 * @return array<int<0, 9>|'name', int>
 */
function removed_keys(array $shape): array
{
    return array_splice($shape, 0, 1); // @mago-expect analysis:invalid-return-statement
}

/**
 * @param array{5: int, name: int} $shape
 *
 * @return array<int<0, max>|'name', int>
 */
function removed(array $shape): array
{
    return array_splice($shape, 0, 1);
}

/**
 * @param array{5: int, name: int} $shape
 *
 * @return array<int<0, max>|'name', int>
 */
function left(array $shape): array
{
    array_splice($shape, 0, 1);

    return $shape;
}
