<?php

declare(strict_types=1);

class PropertyItemWriteHolder
{
    /** @var array{k: ?int} */
    public array $own = ['k' => null];
}

function property_item_write_forgets_possibly_same_object(
    PropertyItemWriteHolder $written,
    PropertyItemWriteHolder $other,
    bool $flag,
): void {
    if ($flag && $other->own['k'] === null) {
        return;
    }

    $written->own['k'] = null;

    if ($flag && $other->own['k'] === null) {
        echo 'null';
    }
}
