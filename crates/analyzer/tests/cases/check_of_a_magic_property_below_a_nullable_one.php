<?php

declare(strict_types=1);

final class MagicNode
{
    public function __get(string $name): ?static
    {
        return $name === 'none' ? null : $this;
    }
}

/** @template T */
final class MagicBag
{
    /** @return T|null */
    public function __get(string $name): mixed
    {
        return null;
    }
}

final class MagicHolder
{
    /** @var MagicBag<MagicNode>|null */
    public ?MagicBag $bag = null;
}

function read_below_a_magic_property(MagicNode $node): void
{
    if ($node->left?->right === null) {
        return;
    }

    \Mago\confirm($node->left->right, 'MagicNode');
}

function read_an_item_of_a_bag(MagicHolder $holder): void
{
    if ($holder->bag?->item === null) {
        return;
    }

    \Mago\confirm($holder->bag->item, 'MagicNode');
}
