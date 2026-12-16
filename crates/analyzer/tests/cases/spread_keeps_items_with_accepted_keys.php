<?php

function takes_int(int $value): void
{
}

/**
 * @param iterable<int|false, string> $int_or_false
 *
 * @mago-expect analysis:invalid-array-element-key
 */
function spread_values_are_kept(iterable $int_or_false): void
{
    foreach ([...$int_or_false] as $value) {
        // @mago-expect analysis:invalid-argument
        takes_int($value);
    }
}

/**
 * @param iterable<string|false, string> $string_or_false
 *
 * @mago-expect analysis:invalid-array-element-key
 */
function spread_string_keys_are_kept(iterable $string_or_false): void
{
    foreach ([...$string_or_false] as $key => $_) {
        // @mago-expect analysis:invalid-argument
        takes_int($key);
    }
}

/**
 * @param iterable<int, string> $strings
 *
 * @return list{'END', ...<string>}
 */
function end_is_not_first(iterable $strings): array
{
    // @mago-expect analysis:invalid-return-statement
    return [...$strings, 'END'];
}
