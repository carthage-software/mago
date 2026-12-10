<?php

declare(strict_types=1);

/**
 * @param array<int, string> $names
 */
function next_name(int $id, array $names, string $letters): string
{
    $row = [$id + 1 => 'x'];
    $names[$id / 2] = 'y';
    // @mago-expect analysis:redundant-null-coalesce
    $previous = $names[$id / 2] ?? '-';

    return $row[$id + 1] . $previous . $letters[$id / 2];
}

/** @return 'b' */
function integral_float_index(): string
{
    $letters = ['a', 'b', 'c'];

    return $letters[1.0];
}

/** @return array{0: 'b', 1: 'a', 2: 'c'} */
function literal_float_keys(): array
{
    // @mago-expect analysis:implicit-float-to-int-cast,implicit-float-to-int-cast
    return [1.5 => 'a', INF => 'b', 2.0 => 'c'];
}

/** @param array<int, string> $names */
function fractional_index(array $names): string
{
    // @mago-expect analysis:implicit-float-to-int-cast
    return $names[2.7] ?? '';
}
