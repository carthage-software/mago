<?php

declare(strict_types=1);

final class Totals
{
    public static int $current = 0;
}

function row_under_an_int_cast(string $id): int
{
    $rows = [];
    $rows[(int) $id]['count'] = 1;
    $row = $rows[(int) $id];

    return $row['count'];
}

/**
 * @param array<int, array{count?: int}> $rows
 */
function row_that_may_lack_the_key(array $rows, string $id): int
{
    $rows[(int) $id]['count'] = 1;
    $row = $rows[(int) $id];

    return $row['count'];
}

function row_under_a_static_property(): void
{
    $rows = [];
    $rows[Totals::$current]['tags'][] = 'x';

    if (count($rows[Totals::$current]['tags']) > 3) {
        echo 'many tags';
    }
}
