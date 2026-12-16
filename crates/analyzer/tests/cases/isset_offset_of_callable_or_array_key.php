<?php

/** @return class-string|non-empty-string|object */
function isset_offset(callable $h): mixed
{
    if (isset($h[0])) {
        return $h[0];
    }

    return 'none';
}

/** @return class-string|non-empty-string|object|null */
function coalesced_offset(callable $h): mixed
{
    return $h[0] ?? null;
}

/**
 * @param array-key $k
 *
 * @return non-empty-string
 */
function isset_array_key($k): string
{
    if (isset($k[0])) {
        return $k;
    }

    return 'x';
}
