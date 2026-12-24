<?php

declare(strict_types=1);

/** @param array{k: int, j: int}|array{} $value */
function empty_or_full(array $value): void {}

/** @param array{k: int, j: int} $value */
function full(array $value): void {}

/** @param list<array{}|array{a: int}> $rows */
function empty_or_a_rows(array $rows): void {}

function empty_array_kept_apart_from_shapes(): void
{
    $a = [];
    if (rand(0, 1)) {
        $a = ['k' => 1, 'j' => 2];
    }

    empty_or_full($a);

    if ($a !== []) {
        full($a);
    }

    $rows = [];
    $rows[] = [];
    $rows[] = ['a' => 1];
    empty_or_a_rows($rows);
}

/** @param list<string> $items */
function empty_array_kept_apart_in_loops(array $items): int
{
    $totals = [];
    foreach ($items as $item) {
        if ($totals === []) {
            $totals = ['count' => 1, 'length' => strlen($item)];
        } else {
            $totals = ['count' => $totals['count'] + 1, 'length' => $totals['length'] + strlen($item)];
        }
    }

    return $totals === [] ? 0 : $totals['length'];
}

function empty_array_kept_apart_still_warns(bool $flag): int
{
    $a = [];
    if ($flag) {
        $a = ['k' => 1];
    }

    return $a['k']; // @mago-expect analysis:possibly-undefined-string-array-index,nullable-return-statement,invalid-return-statement
}
