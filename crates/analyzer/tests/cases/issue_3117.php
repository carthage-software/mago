<?php

declare(strict_types=1);

/**
 * @template Tv
 *
 * @param iterable<Tv> $first
 * @param iterable<Tv> ...$rest
 *
 * @return list<Tv>
 */
function issue_3117_concat(iterable $first, iterable ...$rest): array
{
    $result = [];
    foreach ([$first, ...$rest] as $iterable) {
        foreach ($iterable as $v) {
            $result[] = $v;
        }
    }

    return $result;
}

/**
 * @param list<list<int>> $lists
 *
 * @return list<list<int>|Closure(int, int): int>
 */
function issue_3117_concat_example(array $lists): array
{
    return issue_3117_concat($lists, [static fn(int $a, int $b): int => $a <=> $b]);
}

/**
 * @template Tk of array-key
 * @template Tv
 *
 * @param iterable<Tk, Tv> $first
 * @param iterable<Tk, Tv> ...$rest
 *
 * @return array<Tk, Tv>
 */
function issue_3117_merge(iterable $first, iterable ...$rest): array
{
    $result = [];
    foreach ([$first, ...$rest] as $iterable) {
        foreach ($iterable as $k => $v) {
            $result[$k] = $v;
        }
    }

    return $result;
}

/** @return Closure(array<array-key, mixed>): array<array-key, mixed> */
function issue_3117_no_changes(): Closure
{
    return static fn(array $data): array => $data;
}

/** @return array<string, Closure(array<array-key, mixed>): array<array-key, mixed>> */
function issue_3117_merge_example(bool $flag): array
{
    $middle = [];

    if ($flag) {
        $middle['b'] = issue_3117_no_changes();
    }

    return issue_3117_merge(
        ['a' => static fn(array $data): array => ['x' => 1] + $data],
        $middle,
        ['c' => issue_3117_no_changes()],
    );
}
