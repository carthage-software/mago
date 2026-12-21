<?php

declare(strict_types=1);

final class InstanceofDefaultItem
{
}

/**
 * @param FilterIterator<int, InstanceofDefaultItem, Traversable<int, InstanceofDefaultItem>> $_iterator
 */
function instanceof_default_take(FilterIterator $_iterator): void
{
}

/**
 * @param Iterator<int, InstanceofDefaultItem> $iterator
 */
function instanceof_descendant_fills_default_from_bound_templates(Iterator $iterator): void
{
    if ($iterator instanceof FilterIterator) {
        instanceof_default_take($iterator);
    }
}
