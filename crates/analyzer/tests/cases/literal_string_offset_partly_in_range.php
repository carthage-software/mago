<?php

declare(strict_types=1);

function literal_string_offset_any_int(int $i): string
{
    $s = 'ab';

    return $s[$i];
}

/** @param int<0, 2> $i */
function literal_string_offset_partly_in_range(int $i): string
{
    $s = 'ab';

    return $s[$i];
}

/** @param 0|5 $i */
function literal_string_offset_union_partly_in_range(int $i): string
{
    $s = 'ab';

    return $s[$i];
}

/** @param int<2, max> $i */
function literal_string_offset_past_the_end(int $i): string
{
    $s = 'ab';

    // @mago-expect analysis:invalid-array-index
    return $s[$i];
}
