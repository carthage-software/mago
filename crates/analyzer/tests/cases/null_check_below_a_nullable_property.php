<?php

declare(strict_types=1);

final class LinkedItem
{
    public ?LinkedItem $next = null;

    public ?string $name = null;
}

function check_equal_to_null(LinkedItem $item): void
{
    // @mago-expect analysis:possibly-null-property-access
    if ($item->next->name === null) {
        return;
    }

    \Mago\confirm($item->next->name, 'string');
    \Mago\confirm($item->next, 'LinkedItem');
}

function check_not_equal_to_null(LinkedItem $item): void
{
    // @mago-expect analysis:possibly-null-property-access
    if ($item->next->name !== null) {
        \Mago\confirm($item->next->name, 'string');
    } else {
        \Mago\confirm($item->next, 'LinkedItem|null');
    }
}

function check_in_a_match(LinkedItem $item): string
{
    // @mago-expect analysis:possibly-null-property-access
    return null !== $item->next->name ? $item->next->name : 'none';
}
