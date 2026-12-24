<?php

declare(strict_types=1);

/**
 * @param array{count: int} $counts
 *
 * @return 6|null
 */
function increment_narrowed_offset(array $counts): ?int
{
    if ($counts['count'] === 5) {
        ++$counts['count'];

        return $counts['count'];
    }

    return null;
}

/**
 * @param array{count: int} $counts
 *
 * @return 4|null
 */
function decrement_narrowed_offset(array $counts): ?int
{
    if ($counts['count'] === 5) {
        $counts['count']--;

        return $counts['count'];
    }

    return null;
}
