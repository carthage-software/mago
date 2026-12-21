<?php

declare(strict_types=1);

/**
 * @param list{0: string, 1?: string, 2?: string} $parts
 *
 * @return list{0: string, 1?: string}
 */
function count_check_not_three(array $parts): array
{
    if (count($parts) === 3) {
        return [$parts[0]];
    }

    return $parts;
}

/**
 * @param array{a: int}|array{b: int, c: int} $x
 */
function count_check_excludes_the_shape(array $x): int
{
    if (count($x) === 2) {
        return 0;
    }

    return $x['a'];
}

/**
 * @param list{0: string, 1?: int, 2?: bool, 3?: float} $parts
 *
 * @return list{0: string, 1?: int}
 */
function count_check_below_three(array $parts): array
{
    if (count($parts) >= 3) {
        return [$parts[0]];
    }

    return $parts;
}
