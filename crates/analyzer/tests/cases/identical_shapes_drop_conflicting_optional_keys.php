<?php

declare(strict_types=1);

/**
 * @param array{a?: int} $a
 * @param array{a?: string} $b
 */
function count_both(array $a, array $b): int
{
    if ($a === $b) {
        return count($a);
    }

    return -1;
}

/**
 * @param array{a?: int, b?: int} $a
 * @param array{a?: string, b?: int} $b
 */
function wrong_return(array $a, array $b): string
{
    if ($a === $b) {
        /** @mago-expect analysis:invalid-return-statement */
        return $a['b'] ?? 0;
    }

    return '';
}

/**
 * @param list{0?: int, 1?: string} $a
 * @param list{0?: int, 1?: float} $b
 */
function first_of_lists(array $a, array $b): int
{
    if ($a === $b) {
        return $a[0] ?? 0;
    }

    return -1;
}

/**
 * @param array{a?: int, ...<string, int>} $a
 * @param array{a?: string, ...<string, int>} $b
 */
function unsealed(array $a, array $b): int
{
    if ($a === $b) {
        return count($b);
    }

    return -1;
}
