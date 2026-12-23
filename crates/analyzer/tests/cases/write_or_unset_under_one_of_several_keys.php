<?php

declare(strict_types=1);

/**
 * @param array{a: array{x: int, y: int}} $rows
 * @param 'a'|'b' $key
 */
function unset_under_one_of_several_keys(array $rows, string $key): ?int
{
    unset($rows[$key]['x']);

    // @mago-expect analysis:possibly-undefined-string-array-index
    return $rows['a']['x'];
}

/**
 * @param array{a: int, b: int} $values
 * @param 'a'|'c' $key
 */
function unset_one_of_several_keys_keeps_the_others(array $values, string $key): int
{
    unset($values[$key]);

    return $values['b'];
}

/**
 * @param array{a: int, ...<string, int>} $values
 * @param 'c'|'d' $key
 *
 * @return array{a: int, c?: int|'x', d?: int|'x', ...<string, int>}
 */
function write_under_a_key_the_rest_covers(array $values, string $key): array
{
    $values[$key] = 'x';

    return $values;
}

/**
 * @param array{a: int, ...<string, int>} $values
 * @param 'c'|'d' $key
 */
function write_under_a_key_the_rest_covers_keeps_the_rest_value(array $values, string $key): string
{
    $values[$key] = 'x';

    // @mago-expect analysis:invalid-return-statement
    return $values['c'] ?? 'y';
}
