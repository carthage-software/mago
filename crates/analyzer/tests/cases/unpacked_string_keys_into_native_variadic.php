<?php

declare(strict_types=1);

/**
 * @param array<string, array<int>> $by_name
 * @param array<array<int>> $by_key
 * @param list<array<int>> $by_position
 */
function merge_all(array $by_name, array $by_key, array $by_position): void
{
    /** @mago-expect analysis:invalid-named-argument */
    $_ = array_merge(...$by_name);
    /** @mago-expect analysis:possibly-invalid-named-argument */
    $_ = array_merge(...$by_key);
    $_ = array_merge(...$by_position);
    $_ = array_merge(...array_values($by_key));
    /** @mago-expect analysis:possibly-invalid-named-argument */
    $_ = array_replace(...$by_key);
    /** @mago-expect analysis:named-argument-not-allowed */
    $_ = array_replace(...$by_name);
}

/**
 * @param array<int> $first
 * @param array<int> ...$rest
 */
function diff_rest(array $first, array ...$rest): void
{
    /** @mago-expect analysis:possibly-invalid-named-argument */
    $_ = array_diff($first, ...$rest);
    $_ = array_diff($first, ...array_values($rest));
    $_ = call_user_func('diff_rest', $first, ...$rest);
}

/**
 * @param array<string, int> $by_name
 * @param array<int> $by_key
 */
function highest(array $by_name, array $by_key): int
{
    /** @mago-expect analysis:possibly-invalid-named-argument */
    $_ = max(...$by_name);
    /** @mago-expect analysis:possibly-invalid-named-argument */
    return max(...$by_key);
}

/**
 * @param array<int> $first
 * @param array<int> ...$rest
 */
function user_rest(array $first, array ...$rest): void
{
    diff_rest($first, ...$rest);
}
