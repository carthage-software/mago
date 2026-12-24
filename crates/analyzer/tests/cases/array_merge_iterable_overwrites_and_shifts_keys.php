<?php

declare(strict_types=1);

/**
 * @param array{'a': int, ...<string, int>} $_merged
 */
function array_merge_iterable_take_overwritten(array $_merged): void
{
}

/**
 * @param array<int|string, string> $_merged
 */
function array_merge_iterable_take_shifted(array $_merged): void
{
}

/**
 * @param iterable<string, int> $strings
 * @param iterable<int, string> $ints
 */
function array_merge_iterable_overwrites_and_shifts_keys(iterable $strings, iterable $ints): void
{
    // @mago-expect analysis:possibly-invalid-argument
    $merged = array_merge(['a' => 1], $strings);
    array_merge_iterable_take_overwritten($merged);
    if ($merged['a'] === 1) {
        return;
    }

    // @mago-expect analysis:possibly-invalid-argument
    $shifted = array_merge($ints, ['x']);
    array_merge_iterable_take_shifted($shifted);
}
