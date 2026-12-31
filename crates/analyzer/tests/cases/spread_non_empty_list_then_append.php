<?php

declare(strict_types=1);

/** @param list<int> $first */
function takes_list_and_rest(array $first, mixed ...$rest): void {}

/**
 * @param list<int> $first
 * @param list<int> $second
 */
function takes_two_lists(array $first, array $second, mixed ...$rest): void {}

/** @param non-empty-list<list<int>> $lists */
function spread_non_empty_then_append(array $lists): void
{
    $args = [...$lists, 'last'];

    takes_list_and_rest(...$args);
    takes_two_lists(...$args); // @mago-expect analysis:possibly-invalid-argument
}

/** @param list<list<int>> $maybe_empty_lists */
function spread_possibly_empty_then_append(array $maybe_empty_lists): void
{
    $args = [...$maybe_empty_lists, 'last'];

    takes_list_and_rest(...$args); // @mago-expect analysis:possibly-invalid-argument
}

/**
 * @param string $prefix
 * @param list<int> $first
 */
function takes_prefix_and_list(string $prefix, array $first, mixed ...$rest): void {}

/** @param non-empty-list<list<int>> $lists */
function prefix_spread_non_empty_then_append(array $lists): void
{
    $args = ['head', ...$lists, 'last'];

    takes_prefix_and_list(...$args);
}

/**
 * @param non-empty-list<array<int, int>> $arrays
 * @param callable(int, int): int $comparator
 *
 * @return array<int, int>
 */
function intersect_with_comparator(array $arrays, callable $comparator): array
{
    return array_uintersect(...[...$arrays, $comparator]);
}
