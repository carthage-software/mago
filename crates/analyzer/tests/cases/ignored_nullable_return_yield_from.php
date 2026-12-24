<?php

declare(strict_types=1);

/**
 * @return list<int>|null
 *
 * @ignore-nullable-return
 */
function numbers(): ?array
{
    return [1, 2];
}

/**
 * @return null
 *
 * @ignore-nullable-return
 */
function nothing()
{
    return null;
}

/**
 * @return Generator<int, int, mixed, void>
 */
function generate(): Generator
{
    yield from numbers();
}

/**
 * @return Generator<int, mixed, mixed, void>
 */
function generate_null(): Generator
{
    yield from nothing();
}

foreach (generate() as $n) {
    echo $n;
}
