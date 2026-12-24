<?php

declare(strict_types=1);

/**
 * @psalm-assert-if-true list<int> $v
 */
function list_assertion_is_int_list(mixed $v): bool
{
    return is_array($v) && array_is_list($v);
}

/** @param non-empty-array<int, int> $a */
function list_assertion_non_empty_int_keys(array $a): int
{
    if (list_assertion_is_int_list($a)) {
        return $a[0];
    }

    return 0;
}

/**
 * @param array<array-key, mixed> $a
 *
 * @return list<int>
 */
function list_assertion_array_key(array $a): array
{
    if (list_assertion_is_int_list($a)) {
        return $a;
    }

    return [];
}
