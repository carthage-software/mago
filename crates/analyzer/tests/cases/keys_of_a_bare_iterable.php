<?php

declare(strict_types=1);

/** @return list<array-key> */
function keys_of_an_iterable(iterable $values): array
{
    // @mago-expect analysis:possibly-invalid-argument
    return array_keys($values);
}

/**
 * @param iterable|array{a: int} $values
 */
function keys_of_an_iterable_or_a_shape(iterable $values): bool
{
    // @mago-expect analysis:possibly-invalid-argument
    return in_array('b', array_keys($values), true);
}

/** @param iterable<mixed, int> $values */
function sum_of_an_iterable(iterable $values): int
{
    $sum = 0;
    // @mago-expect analysis:possibly-invalid-argument
    foreach (array_filter($values) as $key => $value) {
        $sum += is_int($key) ? $value : 1;
    }

    return $sum;
}

function keys_of_an_iterable_or_a_default(?iterable $values): string
{
    // @mago-expect analysis:possibly-invalid-argument
    foreach (array_keys($values ?? ['a' => 1]) as $key) {
        if ($key === 'b') {
            return 'b';
        }
    }

    return '';
}

/**
 * @template TKey of array-key
 *
 * @param iterable<TKey, mixed> $values
 *
 * @return list<TKey>
 */
function keys_of_a_typed_iterable(iterable $values): array
{
    // @mago-expect analysis:possibly-invalid-argument
    return array_keys($values);
}
