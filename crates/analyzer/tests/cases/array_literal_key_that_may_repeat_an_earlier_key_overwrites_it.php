<?php

declare(strict_types=1);

/**
 * @param 'a'|'b' $key
 */
function array_literal_string_key_may_overwrite(string $key): string
{
    $array = ['a' => 0, $key => 1];

    return $array['a'] === 1 ? 'overwritten' : 'kept';
}

/**
 * @param int<0, 2> $index
 */
function array_literal_int_key_may_overwrite(int $index): string
{
    $array = [0 => 'z', $index => 'x'];

    return $array[0] === 'x' ? 'overwritten' : 'kept';
}
