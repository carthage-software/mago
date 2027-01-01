<?php

declare(strict_types=1);

/** @param list<int> $first */
function issue_3275_takes(array $first, mixed ...$rest): void {}

/**
 * @param list<int> $first
 * @param list<int> $second
 */
function issue_3275_takes_two(array $first, array $second, mixed ...$rest): void {}

/** @param list<int> $first */
function issue_3275_takes_prefixed(string $prefix, array $first, mixed ...$rest): void {}

/** @param non-empty-list<list<int>> $lists */
function issue_3275_append(array $lists): void
{
    $args = [...$lists, 'last'];

    issue_3275_takes(...$args);
    issue_3275_takes_two(...$args); // @mago-expect analysis:possibly-invalid-argument
    issue_3275_takes_prefixed(...['first', ...$lists, 'last']);
}

/** @param list<list<int>> $lists */
function issue_3275_append_to_possibly_empty(array $lists): void
{
    issue_3275_takes(...[...$lists, 'last']); // @mago-expect analysis:possibly-invalid-argument
}

/**
 * @param non-empty-list<array<int, int>> $arrays
 * @param callable(int, int): int $comparator
 *
 * @return array<int, int>
 */
function issue_3275_comparator(array $arrays, callable $comparator): array
{
    return array_uintersect(...[...$arrays, $comparator]);
}

/**
 * @param list<int> $maybe
 *
 * @return list{int|'a', int|'a'|'b', ...<int|'a'|'b'>}
 */
function issue_3275_each_position_grows(array $maybe): array
{
    return [...$maybe, 'a', 'b'];
}

/**
 * @param list<int> $maybe
 *
 * @return list{int, ...<int|'a'|'b'>}
 */
function issue_3275_first_may_be_appended(array $maybe): array
{
    return [...$maybe, 'a', 'b']; // @mago-expect analysis:invalid-return-statement
}

/**
 * @param non-empty-array<int, int> $ints
 * @param list<float> $floats
 *
 * @return list{int, int|float|'a', ...<int|float|'a'>}
 */
function issue_3275_int_keys(array $ints, array $floats): array
{
    return [...$ints, ...$floats, 'a'];
}

/**
 * @template T of non-empty-list<int>
 *
 * @param T $ints
 *
 * @return list{int, int|'a', ...<int|'a'>}
 */
function issue_3275_template(array $ints): array
{
    return [...$ints, 'a'];
}

/**
 * @param non-empty-list<int>|non-empty-list<float> $numbers
 *
 * @return list{int|float, int|float|'a', ...<int|float|'a'>}
 */
function issue_3275_union(array $numbers): array
{
    return [...$numbers, 'a'];
}

/**
 * @param array{0: int, 1?: float} $shape
 *
 * @return list{int|float, int|float|'a', ...<int|float|'a'>}
 */
function issue_3275_optional_item(array $shape): array
{
    return [...$shape, 'a'];
}

/**
 * @param array{5: string, ...<int, int>} $shape
 *
 * @return list{string, string|int|'a', ...<string|int|'a'>}
 */
function issue_3275_shape_rest_may_come_first(array $shape): array
{
    return [...$shape, 'a']; // @mago-expect analysis:invalid-return-statement
}

/**
 * @param array{5: string, ...<int, int>} $shape
 *
 * @return list{string|int, string|int|'a', ...<string|int|'a'>}
 */
function issue_3275_shape_rest(array $shape): array
{
    return [...$shape, 'a'];
}

/** @param non-empty-list<never> $nothing */
function issue_3275_never(array $nothing): array
{
    return [...$nothing, 'a'];
}
