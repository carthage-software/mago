<?php

declare(strict_types=1);

/**
 * @param array<int, list<int>> $tree
 */
function unshift_possibly_empty_unpacked_values(array $tree, int $node): bool
{
    $pending = [];
    array_unshift($pending, ...($tree[$node] ?? []));

    return $pending === [];
}

/**
 * @param list<int> $values
 */
function push_possibly_empty_unpacked_values(array $values): bool
{
    $out = [];
    array_push($out, ...$values);

    return $out === [];
}

/**
 * @param non-empty-list<int> $values
 */
function push_non_empty_unpacked_values(array $values): bool
{
    $out = [];
    array_push($out, ...$values);

    return $out === [];
}
