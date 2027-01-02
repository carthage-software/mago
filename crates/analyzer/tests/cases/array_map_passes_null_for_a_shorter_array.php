<?php

declare(strict_types=1);

function array_map_short_add(int $first, int $second): int
{
    return $first + $second;
}

function array_map_short_nullable(?int $first, ?int $second): int
{
    return ($first ?? 0) + ($second ?? 0);
}

/**
 * @param list<int> $any
 * @param non-empty-list<int> $filled
 * @param array{int, int, ...<int>} $pair
 */
function array_map_short_accepted(array $any, array $filled, array $pair): void
{
    array_map('array_map_short_nullable', [1], [1, 2]);
    array_map(fn(?int $x, int $y): int => ($x ?? 0) + $y, [1], [1, 2]);
    array_map(fn(int $x): int => $x, [1, 2], [1]);
    array_map(fn(int $x, int $y): int => $x + $y, [1, 2], [3, 4]);
    array_map(fn(int $x, int $y): int => $x + $y, [], []);
    array_map(fn(int $x, int $y): int => $x + $y, $any, $filled);
    array_map(fn(int $x, int $y): int => $x + $y, [1], $any);
    array_map(fn(int $x, int $y): int => $x + $y, $any, $any);

    array_map(fn($x, $y) => \Mago\confirm($y, 'null'), $any, []);
    array_map(fn($x, $y) => \Mago\confirm($x, 'null'), [], $filled);
    array_map(fn($x, $y) => \Mago\confirm($y, 'int(1)|null'), $pair, [1]);
}

/** @param array{int, int, ...<int>} $pair */
function array_map_short_refused(array $pair): void
{
    // @mago-expect analysis:possibly-invalid-argument
    array_map('array_map_short_add', [1], [1, 2]);
    // @mago-expect analysis:invalid-argument
    array_map(array_map_short_add(...), [1, 2], [1]);
    // @mago-expect analysis:invalid-argument
    array_map(fn(int $x, int $y): int => $x + $y, [], [1, 2]);
    // @mago-expect analysis:invalid-argument
    array_map(fn(int $x, int $y): int => $x + $y, $pair, [1]);
}
