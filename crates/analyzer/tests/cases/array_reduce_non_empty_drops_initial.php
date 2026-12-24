<?php

declare(strict_types=1);

/**
 * @param non-empty-list<int> $numbers
 */
function reduce_non_empty(array $numbers): string
{
    return array_reduce($numbers, fn(int|string $carry, int $number): string => $carry . $number, 1);
}

/**
 * @param list<int> $numbers
 */
function reduce_maybe_empty(array $numbers): string
{
    // @mago-expect analysis:invalid-return-statement
    return array_reduce($numbers, fn(int|string $carry, int $number): string => $carry . $number, 1);
}
