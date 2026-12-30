<?php

declare(strict_types=1);

/**
 * @param array{0: int, a: int, b: int} $x
 */
function unset_under_int_index_keeps_string_keys(array $x, int $i): int
{
    unset($x[$i]);

    return $x['a'];
}

/**
 * @param array{0: int, 5: int, a: int} $x
 * @param int<5, 9> $i
 */
function unset_under_int_range_keeps_other_keys(array $x, int $i): int
{
    unset($x[$i]);

    return $x[0] + $x['a'];
}

/**
 * @param array{0: int, a: int} $x
 */
function unset_under_string_index_makes_every_key_optional(array $x, string $s): int
{
    unset($x[$s]);

    // @mago-expect analysis:possibly-undefined-string-array-index,nullable-return-statement,invalid-return-statement
    return $x['a'];
}
