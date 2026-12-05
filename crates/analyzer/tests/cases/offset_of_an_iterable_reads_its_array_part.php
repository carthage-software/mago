<?php

declare(strict_types=1);

/** @param iterable<int, int> $items */
function offset_of_iterable_isset(iterable $items): int
{
    if (isset($items[0])) {
        return $items[0];
    }

    return 0;
}

/** @param iterable<int, int> $items */
function offset_of_iterable_coalesce(iterable $items): int
{
    return $items[0] ?? 0;
}
