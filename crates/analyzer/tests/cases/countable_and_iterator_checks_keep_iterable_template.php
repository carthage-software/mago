<?php

declare(strict_types=1);

/**
 * @template V
 * @template T of iterable<V>
 *
 * @param T $iterable
 *
 * @return T|null
 */
function countable_and_iterator_checks_keep_iterable_template(iterable $iterable): ?iterable
{
    if (is_countable($iterable) && $iterable instanceof Iterator) {
        return $iterable;
    }

    return null;
}

/**
 * @template V
 * @template T of iterable<V>
 *
 * @param T $iterable
 *
 * @return T|null
 */
function countable_check_keeps_iterable_template(iterable $iterable): ?iterable
{
    if (is_countable($iterable)) {
        return $iterable;
    }

    return null;
}

/**
 * @template T of iterable
 *
 * @param T $iterable
 *
 * @return T|null
 */
function iterator_check_keeps_iterable_template(iterable $iterable): ?iterable
{
    if ($iterable instanceof Iterator) {
        return $iterable;
    }

    return null;
}
