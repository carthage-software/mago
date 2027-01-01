<?php

declare(strict_types=1);

/**
 * @param list<int> $ids
 */
function issue_3274_lookup(array $ids, string $key): ?int
{
    $by_id = [];

    foreach ($ids as $id) {
        $by_id[(string) $id] = $id;
    }

    return $by_id[$key];
}

/**
 * @param array<int, int> $by_id
 * @param non-empty-string $non_empty
 * @param numeric-string $numeric
 */
function issue_3274_kinds_of_string(array $by_id, string $key, string $non_empty, string $numeric, int|string $any): int
{
    return $by_id[$key] + $by_id[$non_empty] + $by_id[$numeric] + $by_id[$any];
}

/**
 * @template T of string
 *
 * @param array<int, int> $by_id
 * @param T $key
 */
function issue_3274_template(array $by_id, string $key): int
{
    return $by_id[$key];
}

/**
 * @param array<int, int> $by_id
 * @param non-decimal-int-string $word
 * @param class-string $class
 * @param callable-string $callable
 */
function issue_3274_never_an_int_key(array $by_id, string $word, string $class, string $callable): int
{
    return (
        $by_id[$word] // @mago-expect analysis:mismatched-array-index
        + $by_id[$class] // @mago-expect analysis:invalid-array-index
        + $by_id[$callable] // @mago-expect analysis:mismatched-array-index
        + $by_id['name'] // @mago-expect analysis:mismatched-array-index,possibly-undefined-string-array-index
        + $by_id['007'] // @mago-expect analysis:mismatched-array-index,possibly-undefined-string-array-index
    );
}

/**
 * @param array<int, int> $by_id
 */
function issue_3274_checks(array $by_id, string $key): int
{
    if (isset($by_id[$key])) {
        return $by_id[$key];
    }

    return $by_id[$key] ?? 0;
}

/**
 * @param array<int, int> $by_id
 */
function issue_3274_key_exists(array $by_id, string $key): int
{
    return array_key_exists($key, $by_id) ? $by_id[$key] : 0;
}
