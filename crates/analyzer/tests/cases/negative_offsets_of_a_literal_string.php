<?php

declare(strict_types=1);

function negative_offsets_of_literal(): string
{
    $s = 'foo';

    return $s[-1] . $s[-3] . $s[0];
}

function negative_offset_out_of_range(): string
{
    $s = 'foo';

    return $s[-4];
}
