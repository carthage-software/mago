<?php

declare(strict_types=1);

/**
 * @template T of Traversable<mixed, int>
 *
 * @param T $traversable
 *
 * @return T&Iterator<mixed, int>
 *
 * @throws InvalidArgumentException
 */
function instanceof_narrowed_template_fits_its_intersection(Traversable $traversable): Iterator
{
    if ($traversable instanceof Iterator) {
        return $traversable;
    }

    throw new InvalidArgumentException('Not an iterator.');
}

/**
 * @template T of iterable<int, string>
 *
 * @param T $iterable
 *
 * @return T&Iterator<int, string>
 *
 * @throws InvalidArgumentException
 */
function instanceof_narrowed_iterable_template_fits_its_intersection(iterable $iterable): Iterator
{
    if ($iterable instanceof Iterator) {
        return $iterable;
    }

    throw new InvalidArgumentException('Not an iterator.');
}
