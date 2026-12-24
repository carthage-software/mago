<?php

declare(strict_types=1);

/**
 * @template TShape of array{string, int}
 * @template TNested of TShape
 * @template TObject of object
 *
 * @param TNested $nested
 * @param TObject&Traversable<int, int> $intersection
 *
 * @return list{list<int|string>, list<int>}
 */
function unpack_bounds(array $nested, object $intersection): array
{
    return [[...$nested], [...$intersection]];
}

function unpack_take(string $a, int $b): void
{
    echo $a . $b;
}

/**
 * @template T of list{int, string}
 *
 * @param T $pair
 */
function unpack_call(array $pair): void
{
    // @mago-expect analysis:invalid-argument(2)
    unpack_take(...$pair);
}
