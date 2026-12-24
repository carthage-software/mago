<?php

declare(strict_types=1);

/**
 * @return list<int>
 */
function sealed_list_write_past_end(): array
{
    $list = [1, 2];
    $list[5] = 5;

    // @mago-expect analysis:invalid-return-statement
    return $list;
}

/**
 * @return list<int>
 */
function sealed_list_write_at_end(): array
{
    $list = [1, 2];
    $list[2] = 5;
    $list[0] = 0;

    return $list;
}
