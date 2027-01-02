<?php

declare(strict_types=1);

/** @param array<string, int> $counts */
function no_count(array $counts, string $name): bool
{
    return is_null($counts[$name]);
}

/** @param array<string, int> $counts */
function has_count(array $counts, string $name): bool
{
    return !is_null($counts[$name]);
}

/** @param list<array{id: int}> $rows */
function no_row(array $rows, int $index): string
{
    if (is_null($rows[$index])) {
        return 'missing';
    }

    return 'row ' . $rows[$index]['id'];
}

/** @param array<string, int> $counts */
function known_count(array $counts, string $name): bool
{
    if (!isset($counts[$name])) {
        return false;
    }

    // @mago-expect analysis:docblock-type-contradiction
    return is_null($counts[$name]);
}
