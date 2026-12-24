<?php

declare(strict_types=1);

/** @return 1 */
function first_of_sealed(): int
{
    $items = [1, 'a'];

    return array_shift($items);
}

/** @return 'a' */
function last_of_sealed(): string
{
    $items = [1, 'a'];

    return array_pop($items);
}

/** @param list{int, string, ...<float>} $items */
function first_of_open(array $items): int
{
    return array_shift($items);
}

/** @param list{int, 1?: string, 2?: bool} $items */
function last_with_optional_items(array $items): bool|int|string
{
    return array_pop($items);
}

/** @param list<int> $items */
function first_of_plain(array $items): ?int
{
    return array_shift($items);
}
