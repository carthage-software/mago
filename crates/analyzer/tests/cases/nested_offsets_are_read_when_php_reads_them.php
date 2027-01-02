<?php

declare(strict_types=1);

/** @return 10 */
function nested_offset_order_computed_inner_offset(): int
{
    $grid = [[10, 11], [20, 21]];
    $i = 0;

    return $grid[$i + 0][$i++];
}

/** @return 20 */
function nested_offset_order_variable_inner_offset(): int
{
    $grid = [[10, 11], [20, 21]];
    $i = 0;

    return $grid[$i][$i++];
}

/** @return 10 */
function nested_offset_order_fetched_inner_offset(): int
{
    $grid = [[10, 11], [20, 21]];
    $keys = [0, 1];
    $i = 0;

    return $grid[$keys[$i]][$i++];
}

/** @return 7 */
function nested_offset_order_container_is_read_last(): int
{
    $grid = [[10, 11], [20, 21]];
    $i = 0;

    return $grid[$i + 0][count($grid = [[7, 8]]) - 1];
}
