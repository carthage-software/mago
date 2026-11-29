<?php

declare(strict_types=1);

/**
 * @param list<int> $list
 */
function reference_destructuring_list(array $list): void
{
    [&$first] = $list;
    $first = 5;
}

/**
 * @param array{a: int} $shape
 */
function reference_destructuring_keyed(array $shape): void
{
    ['a' => &$value] = $shape;
    $value = 1;
}
