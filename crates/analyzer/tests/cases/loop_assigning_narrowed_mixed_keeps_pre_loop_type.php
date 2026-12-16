<?php

/** @param list<mixed> $items */
function label(array $items): string
{
    $label = null;
    // @mago-expect analysis:mixed-assignment
    foreach ($items as $item) {
        // @mago-expect analysis:mixed-assignment
        $label = $item ?: 'untitled';
    }

    if (!$label) {
        return 'no items';
    }

    return 'found';
}

function while_loop(mixed $value, int $count): void
{
    $label = null;
    while ($count-- > 0) {
        // @mago-expect analysis:mixed-assignment
        $label = $value ?: 'untitled';
    }

    if (!$label) {
        echo 'none';
    }
}
