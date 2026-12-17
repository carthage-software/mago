<?php

declare(strict_types=1);

/**
 * @template TFirst of int|string
 * @template TSecond of string|bool
 *
 * @param TFirst $first
 * @param TSecond $second
 *
 * @return TFirst|null
 */
function overlap_same(mixed $first, mixed $second): mixed
{
    if ($first === $second) {
        return $first;
    }

    return null;
}

/**
 * @template A of int
 * @template B of string
 *
 * @param A $a
 * @param B $b
 */
function overlap_disjoint(mixed $a, mixed $b): bool
{
    // @mago-expect analysis:redundant-condition-given-docblock-type,docblock-type-contradiction
    if ($a === $b) {
        return true;
    }

    return false;
}
