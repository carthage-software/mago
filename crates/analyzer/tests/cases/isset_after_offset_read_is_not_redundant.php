<?php

declare(strict_types=1);

/** @param list<string> $items */
function third(array $items): string
{
    if ($items[2] === 'x') {
        echo 'x';
    }

    if (isset($items[2])) {
        return $items[2];
    }

    return '';
}
