<?php

declare(strict_types=1);

function write_under_unknown_index_widens_known_elements_append(int $index): int
{
    $grid = [[1], [2]];
    $grid[$index][] = 5;

    return $grid[0][1];
}

function write_under_unknown_index_widens_known_elements_count(int $index): int
{
    $grid = [[1], [2]];
    $grid[$index][] = 5;
    if (count($grid[0]) > 1) {
        return 2;
    }

    return 1;
}

/**
 * @return list{list{int}, list{int}}
 */
function write_under_unknown_index_widens_known_elements_replace(int $index): array
{
    $grid = [[1], [2]];
    $grid[$index] = ['a'];

    // @mago-expect analysis:invalid-return-statement
    return $grid;
}
