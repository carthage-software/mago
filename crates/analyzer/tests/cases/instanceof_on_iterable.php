<?php

declare(strict_types=1);

final class InstanceofOnIterableFinal
{
}

/**
 * @param iterable<string, int> $values
 */
function instanceof_on_iterable_interface(iterable $values): int
{
    if ($values instanceof Countable) {
        $total = count($values);
        foreach ($values as $value) {
            $total += $value;
        }

        return $total;
    }

    return 0;
}

/**
 * @param iterable<int> $values
 */
function instanceof_on_iterable_class(iterable $values): bool
{
    return $values instanceof ArrayObject && $values->count() > 0;
}

/**
 * @param iterable<int> $values
 */
function instanceof_on_iterable_final_class(iterable $values): bool
{
    // @mago-expect analysis:docblock-type-contradiction
    if ($values instanceof InstanceofOnIterableFinal) {
        return true;
    }

    return false;
}
