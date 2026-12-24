<?php

declare(strict_types=1);

/**
 * @param list<string> $names
 *
 * @return array{a: 1, b: 2, c: 3, ...<string, mixed>}
 */
function compact_reads_nested_name_arrays(array $names): array
{
    $a = 1;
    $b = 2;
    $c = 3;
    $d = 4;

    return compact('a', ['b', ['c', [$names, 'd']]]);
}

/**
 * @return array{a: 1, b: 2}
 */
function compact_keeps_names_from_an_array(): array
{
    $a = 1;
    $b = 2;

    return compact('a', ['b']);
}
