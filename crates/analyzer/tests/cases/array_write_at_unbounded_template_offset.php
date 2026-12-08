<?php

declare(strict_types=1);

/**
 * @template Tk
 *
 * @param Tk $key
 *
 * @return array<array-key, int>
 */
function unbounded(mixed $key): array
{
    $result = [];
    // @mago-expect analysis:mixed-array-index
    $result[$key] = 1;

    return $result;
}

/**
 * @template Tk of array-key
 *
 * @param Tk $key
 *
 * @return array<Tk, int>
 */
function bounded(mixed $key): array
{
    $result = [];
    $result[$key] = 1;

    return $result;
}
