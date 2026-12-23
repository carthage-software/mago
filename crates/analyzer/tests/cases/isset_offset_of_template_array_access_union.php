<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param array{num?: T, track?: T}|ArrayAccess<string, T> $tags
 * @param 'num'|'track' $key
 *
 * @return T|null
 */
function isset_offset_of_template_array_access_union(array|ArrayAccess $tags, string $key): mixed
{
    if (isset($tags[$key])) {
        return $tags[$key];
    }

    return null;
}
