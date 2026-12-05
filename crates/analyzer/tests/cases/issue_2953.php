<?php

declare(strict_types=1);

/** @param list<float> $row */
function issue_2953_if(array $row, int $n, bool $flag): float
{
    assert(isset($row[$n]));
    if ($flag) {
        echo 'x';
    }

    return $row[$n];
}

/** @param list<float> $row */
function issue_2953_if_else(array $row, int $n, bool $flag): float
{
    assert(isset($row[$n]));
    if ($flag) {
        echo 'x';
    } else {
        echo 'y';
    }

    return $row[$n];
}

/** @param list<list<float>> $rows */
function issue_2953_nested(array $rows, int $i, int $n, bool $flag): float
{
    assert(isset($rows[$i][$n], $rows[$i][$i]));
    if ($flag) {
        echo 'x';
    }

    return $rows[$i][$n] + $rows[$i][$i];
}

/** @param list<float> $row */
function issue_2953_unset(array $row, int $n, bool $flag): ?float
{
    assert(isset($row[$n]));
    if ($flag) {
        unset($row[$n]);
    }

    return $row[$n] ?? null;
}
