<?php

declare(strict_types=1);

interface A
{
}

interface B
{
}

/**
 * @param array<A> $x
 * @param array<B> $y
 */
function arrays_of_unrelated_objects(array $x, array $y): void
{
    if ($x === $y) {
        if ($x === []) {
            echo 'empty';
        }
    }
}

/**
 * @param list<A> $x
 * @param list<B> $y
 */
function lists_of_unrelated_objects(array $x, array $y): void
{
    if ($x === $y) {
        if ($x === []) {
            echo 'empty';
        }
    }
}

/**
 * @param array<int> $x
 * @param array<string> $y
 *
 * @return array{}
 */
function arrays_of_disjoint_values(array $x, array $y): array
{
    if ($x === $y) {
        return $x;
    }

    return [];
}

/**
 * @param list<int> $x
 * @param list<string> $y
 *
 * @return array{}
 */
function lists_of_disjoint_values(array $x, array $y): array
{
    if ($x === $y) {
        return $x;
    }

    return [];
}
