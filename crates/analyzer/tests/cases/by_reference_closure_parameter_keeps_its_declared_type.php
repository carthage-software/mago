<?php

declare(strict_types=1);

/** @param list<array{id: int}> $rows */
function adds_a_key(array $rows): void
{
    array_walk($rows, static function (array &$row): void {
        $row['name'] = 'x';
    });
}

/** @param array<string, int> $row */
function changes_the_type(array $row): void
{
    array_walk($row, static function (mixed &$value): void {
        $value = [$value];
    });
}

/** @param array<string, int> $row */
function keeps_a_narrow_type(array $row): void
{
    array_walk($row, static function (int &$value): void {
        // @mago-expect analysis:reference-constraint-violation
        $value = 'x';
    });
}
