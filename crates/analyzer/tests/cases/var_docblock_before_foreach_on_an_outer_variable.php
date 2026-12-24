<?php

declare(strict_types=1);

final class Item
{
    public string $name = '';
}

function outer_variable(null|string $s): void
{
    /** @var string $s */
    foreach ([1, 2] as $x) {
        echo $s . $x;
    }
}

/**
 * @param list<mixed> $items
 */
function loop_variable(array $items): void
{
    /** @var Item $item */
    foreach ($items as $item) {
        echo $item->name;
    }
}
