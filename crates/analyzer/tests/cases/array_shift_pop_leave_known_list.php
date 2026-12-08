<?php

declare(strict_types=1);

/** @param list{int, string} $pair */
function last_string(array $pair): string
{
    array_shift($pair);

    return array_pop($pair);
}

/** @return list{2} */
function shifted(): array
{
    $queue = [1, 2];
    array_shift($queue);

    return $queue;
}

/** @param list{int, string, ...<float>} $items */
function shifted_open(array $items): string
{
    array_shift($items);

    return $items[0];
}

/** @return array{} */
function emptied(): array
{
    $stack = [1];
    array_pop($stack);
    array_pop($stack);

    return $stack;
}

/**
 * @param list{int, 1?: string} $items
 * @return list<int|string>
 */
function optional_item(array $items): array
{
    array_shift($items);

    return $items;
}
