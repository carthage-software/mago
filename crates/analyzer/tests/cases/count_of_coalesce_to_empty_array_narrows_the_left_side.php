<?php

declare(strict_types=1);

/**
 * @param list<int>|null $a
 */
function count_of_coalesce_identical(?array $a): int
{
    if (count($a ?? []) === 2) {
        return $a[0];
    }

    return 0;
}

/**
 * @param list<int>|null $a
 */
function count_of_coalesce_identical_on_the_left(?array $a): int
{
    if (2 === count($a ?? [])) {
        return $a[0];
    }

    return 0;
}
