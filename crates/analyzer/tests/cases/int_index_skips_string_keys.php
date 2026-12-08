<?php

declare(strict_types=1);

/** @param array{label: string, ...<int, int>} $open */
function at(array $open, int $index): int
{
    return $open[$index];
}

/** @param array{1: 'one', 2: 'two'} $names */
function named(array $names, string $digit): ?string
{
    return $names[$digit] ?? null;
}
