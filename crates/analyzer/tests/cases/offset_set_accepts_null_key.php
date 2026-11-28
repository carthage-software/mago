<?php

declare(strict_types=1);

/**
 * @param ArrayObject<int, int> $object
 * @param ArrayIterator<int, int> $iterator
 */
function offset_set_null_key(ArrayObject $object, ArrayIterator $iterator): void
{
    $object->offsetSet(null, 1);
    $iterator->offsetSet(null, 2);
    $object->offsetSet('k', 4);
}
