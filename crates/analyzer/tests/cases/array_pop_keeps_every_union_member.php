<?php

declare(strict_types=1);

function array_pop_keeps_every_union_member_take_string(string $value): void
{
    echo $value;
}

/**
 * @param list{int, int}|list{string, string} $pair
 */
function array_pop_keeps_every_union_member(array $pair): void
{
    array_pop($pair);
    if (is_string($pair[0])) {
        array_pop_keeps_every_union_member_take_string($pair[0]);
    }
}

/**
 * @param list{int, int}|list{string, string} $pair
 */
function array_shift_keeps_every_union_member(array $pair): void
{
    array_shift($pair);
    if (is_string($pair[0])) {
        array_pop_keeps_every_union_member_take_string($pair[0]);
    }
}
