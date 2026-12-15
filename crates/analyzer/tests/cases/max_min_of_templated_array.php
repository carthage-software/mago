<?php

declare(strict_types=1);

/**
 * @template T of non-empty-list<int>
 * @param T $numbers
 */
function templated_largest(array $numbers): int
{
    return max($numbers);
}

/**
 * @template T of non-empty-list<int>
 * @param T $numbers
 */
function templated_smallest(array $numbers): int
{
    return min($numbers);
}
