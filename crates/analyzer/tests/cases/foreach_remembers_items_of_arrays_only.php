<?php

declare(strict_types=1);

/**
 * @param iterable<string, int> $items
 *
 * @mago-expect analysis:invalid-array-access
 */
function read_item_of_an_iterable(iterable $items): void
{
    foreach ($items as $key => $_) {
        echo $items[$key];
    }
}

/** @param ArrayObject<string, int> $items */
function read_item_of_an_array_object(ArrayObject $items): void
{
    foreach ($items as $key => $_) {
        \Mago\confirm($items[$key], 'int');
    }
}

/** @param array<string, int> $items */
function read_item_of_an_array(array $items): void
{
    foreach ($items as $key => $_) {
        \Mago\confirm($items[$key], 'int');
    }
}
