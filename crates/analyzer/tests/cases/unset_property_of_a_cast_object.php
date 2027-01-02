<?php

declare(strict_types=1);

function unset_cast_property(): int
{
    $object = (object) ['a' => 'v', 'b' => 1];
    unset($object->a);
    $object->a = 3;

    return $object->a + $object->b;
}

/**
 * @return object{b: int}
 */
function unset_cast_property_leaves_the_others(): object
{
    $object = (object) ['a' => 'v', 'b' => 1];
    unset($object->a);

    return $object;
}
