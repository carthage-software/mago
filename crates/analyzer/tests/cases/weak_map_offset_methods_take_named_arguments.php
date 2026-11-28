<?php

declare(strict_types=1);

/** @param WeakMap<stdClass, int> $map */
function weak_map_named_arguments(WeakMap $map, stdClass $key): int
{
    $map->offsetSet(object: $key, value: 1);

    return $map->offsetExists(object: $key) ? $map->offsetGet(object: $key) : 0;
}
