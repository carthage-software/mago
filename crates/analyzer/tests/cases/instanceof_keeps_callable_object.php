<?php

declare(strict_types=1);

/**
 * @param callable-object $callback
 */
function instanceof_callable_object(object $callback): int
{
    if ($callback instanceof Countable) {
        $callback();

        return count($callback);
    }

    return 0;
}

function instanceof_after_method_exists(object $object): void
{
    if (method_exists($object, 'save') && $object instanceof Countable) {
        $object->save();
    }
}
