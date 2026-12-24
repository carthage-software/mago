<?php

declare(strict_types=1);

/**
 * @template K of array-key
 * @template V
 *
 * @param iterable<K, V>|(Closure(): Generator<K, V, mixed, void>) $source
 *
 * @return array<K, V>
 */
function iterable_or_generator_collect(iterable|Closure $source): array
{
    return [];
}

/** @return array<'a', 1> */
function iterable_or_generator_from_closure(): array
{
    return iterable_or_generator_collect(function () {
        yield 'a' => 1;
    });
}
