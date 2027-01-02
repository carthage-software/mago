<?php

declare(strict_types=1);

/**
 * @param array{a?: array{days: int}, b?: int} $items
 * @param 'a'|'b' $key
 */
function read_before_the_key_is_known(array $items, string $key): void
{
    // @mago-expect analysis:possibly-undefined-string-array-index
    $item = $items[$key];

    if ($key === 'a') {
        if (is_null($items[$key])) {
            echo 'missing';
        }

        if (!is_array($items[$key])) {
            echo 'missing';
        }

        // @mago-expect analysis:possibly-null-array-access
        echo $items[$key]['days'];
    }

    echo gettype($item);
}

/**
 * @param array{a?: array{days: int}, b?: int} $items
 * @param 'a'|'b' $key
 */
function set_before_the_key_is_known(array $items, string $key): int
{
    if (array_key_exists($key, $items) && $key === 'a') {
        return $items[$key]['days'];
    }

    if (isset($items[$key]) && $key === 'b') {
        return $items[$key];
    }

    return 0;
}

/**
 * @param array{a: array{days: int}, b: int} $items
 * @param 'a'|'b' $key
 */
function required_items(array $items, string $key): int
{
    $item = $items[$key];

    if ($key === 'a') {
        return $items[$key]['days'];
    }

    return is_int($item) ? $item : 0;
}
