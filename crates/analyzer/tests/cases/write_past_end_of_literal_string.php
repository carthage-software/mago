<?php

declare(strict_types=1);

function write_past_end_of_literal_string(): string
{
    $s = 'abc';
    $s[5] = 'x';

    return $s;
}

function write_into_empty_literal_string(): string
{
    $s = '';
    $s[3] = 'x';

    return $s;
}

function write_before_start_of_literal_string(): string
{
    $s = 'abc';
    // @mago-expect analysis:invalid-array-index
    $s[-4] = 'x';

    return $s;
}
