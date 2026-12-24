<?php

declare(strict_types=1);

/** @param non-empty-list<string> $list */
function loose_empty_needs_non_empty_list(array $list): void
{
    echo count($list);
}

/** @param non-empty-array<array-key, mixed> $array */
function loose_empty_needs_non_empty_array(array $array): void
{
    echo count($array);
}

/** @param list<string> $list */
function loose_empty_not_equal(array $list): void
{
    if ($list != []) {
        loose_empty_needs_non_empty_list($list);
    }
}

/** @param list<string> $list */
function loose_empty_equal_returns(array $list): void
{
    if ($list == []) {
        return;
    }

    loose_empty_needs_non_empty_list($list);
}

/** @param list<string>|string $value */
function loose_empty_union(array|string $value): void
{
    if ($value != [] && is_array($value)) {
        loose_empty_needs_non_empty_list($value);
    }
}

/**
 * @template T of array
 *
 * @param T $value
 */
function loose_empty_template(array $value): void
{
    if ($value != []) {
        loose_empty_needs_non_empty_array($value);
    }
}
