<?php

declare(strict_types=1);

class HookedNode
{
    public self $parent {
        set(self $value) {
            \Mago\confirm($value, 'HookedNode');
            $this->parent = $value;
        }
    }

    public ?self $next {
        set(?self $value) {
            \Mago\confirm($value, 'HookedNode|null');
            $this->next = $value;
        }
    }

    public function __construct(self $parent)
    {
        $this->parent = $parent;
        $this->next = null;
    }
}

final class HookedLeaf extends HookedNode {}

function set_hooked_node(HookedLeaf $leaf, HookedNode $node): void
{
    $leaf->parent = $node;
    $leaf->next = $node;
}
