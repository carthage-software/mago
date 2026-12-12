<?php

declare(strict_types=1);

/**
 * @param non-empty-list<array{int, int}> $tuples
 */
function zip_takes_int_tuples(array $tuples): void
{
    echo count($tuples);
}

/**
 * @param list<array{string, string}> $tuples
 */
function zip_takes_string_tuples(array $tuples): void
{
    echo count($tuples);
}

/**
 * @param list<array{string, int}> $tuples
 */
function zip_takes_unpadded_tuples(array $tuples): void
{
    echo count($tuples);
}

/**
 * @param array<string, string> $map
 * @param list<int> $numbers
 */
function zip_arrays(array $map, array $numbers): void
{
    zip_takes_int_tuples(array_map(null, ['a' => 1, 'b' => 2], [3, 4]));
    zip_takes_string_tuples(array_map(null, $map, $map));

    // @mago-expect analysis:possibly-invalid-argument
    zip_takes_unpadded_tuples(array_map(null, $map, $numbers));
}
