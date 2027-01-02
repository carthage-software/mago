<?php

declare(strict_types=1);

function either_order(bool $flag): string
{
    $pair = $flag ? [1 => 'a', 0 => 'b'] : [0 => 'b', 1 => 'a'];
    if (array_is_list($pair)) {
        return 'list';
    }

    return $pair === ['b', 'a'] ? 'same' : 'other';
}

function always_out_of_order(): bool
{
    $pair = [1 => 'a', 0 => 'b'];

    // @mago-expect analysis:redundant-comparison
    return $pair === ['b', 'a'];
}
