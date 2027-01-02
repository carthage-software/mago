<?php

declare(strict_types=1);

namespace MissingListIndexAnotherListHolds;

/** @param list{1}|list{1, 2} $values */
function check(array $values): bool
{
    return isset($values[1]);
}

function fall_back(bool $both): int
{
    $values = $both ? [1, 2] : [1];

    return $values[1] ?? 0;
}

/** @param list{1}|list{1, 2} $values */
function read(array $values): ?int
{
    return $values[1]; // @mago-expect analysis:possibly-undefined-int-array-index
}

function check_a_fixed_list(): bool
{
    $values = [1, 2];

    return isset($values[5]); // @mago-expect analysis:impossible-nonnull-entry-check
}
