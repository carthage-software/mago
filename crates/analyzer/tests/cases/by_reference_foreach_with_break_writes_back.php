<?php

declare(strict_types=1);

/** @param list<int|string> $items */
function takes(array $items): void
{
    echo count($items);
}

/** @param list<int|string> $items */
function clear_until_int(array $items): void
{
    foreach ($items as &$item) {
        if (is_int($item)) {
            break;
        }

        $item = null;
    }

    unset($item);

    // @mago-expect analysis:possibly-invalid-argument
    takes($items);
}

/**
 * @param list<int|string> $items
 *
 * @return list<int|string|null>
 */
function clear_strings(array $items): array
{
    foreach ($items as &$item) {
        if (is_int($item)) {
            continue;
        }

        $item = null;
    }

    unset($item);

    return $items;
}
