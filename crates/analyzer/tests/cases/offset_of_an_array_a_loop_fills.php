<?php

declare(strict_types=1);

/**
 * @param list<string> $tokens
 *
 * @return array<int, string>
 */
function each_builds_on_the_last(array $tokens): array
{
    $queries = [];
    for ($i = 0; $i < count($tokens); ++$i) {
        if (0 < $i) {
            $queries[$i] = $queries[$i - 1] . '&';
        } else {
            $queries[$i] = '';
        }

        $queries[$i] .= $tokens[$i];
    }

    return $queries;
}

function takes_an_id(int $id): int
{
    return $id;
}

function reads_some_of_them(): int
{
    $parents = [];
    for ($i = 0; $i < 5; $i++) {
        $parents[$i] = takes_an_id($i);
    }

    $sum = 0;
    foreach ([2, 3, 4] as $index) {
        $sum += takes_an_id($parents[$index]);
    }

    return $sum;
}

function reads_nested_items(int $height, int $width): int
{
    $colors = [];
    for ($y = 0; $y < $height; $y++) {
        for ($x = 0; $x < $width; $x++) {
            $colors[$y][$x] = takes_an_id($x);
        }
    }

    $sum = 0;
    for ($y = 0; $y < $height; $y++) {
        for ($x = 0; $x < $width; $x++) {
            $sum += $colors[$height - 1 - $y][$width - 1 - $x];
        }
    }

    return $sum;
}
