<?php

declare(strict_types=1);

/**
 * @param RecursiveIterator<int, string> $iterator
 */
function recursive_children(RecursiveIterator $iterator): int
{
    if (!$iterator->hasChildren()) {
        return 0;
    }

    $children = $iterator->getChildren();
    if ($children === null) {
        return 0;
    }

    return iterator_count($children);
}
