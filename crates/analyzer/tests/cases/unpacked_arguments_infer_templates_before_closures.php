<?php

declare(strict_types=1);

function takes_int(int $i): void
{
    echo $i;
}

/** @param non-empty-list<list<int>> $lists */
function map_unpacked(array $lists): void
{
    foreach (array_map(fn($v) => $v, ...$lists) as $v) {
        takes_int($v);
    }
}

/**
 * @template T
 *
 * @param callable(T): void $callback
 * @param T ...$values
 */
function each(callable $callback, mixed ...$values): void
{
    foreach ($values as $value) {
        $callback($value);
    }
}

/** @param list<int> $numbers */
function each_unpacked(array $numbers): void
{
    each(function ($n): void {
        takes_int($n);
    }, ...$numbers);
}
