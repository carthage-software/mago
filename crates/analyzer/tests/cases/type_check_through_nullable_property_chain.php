<?php

declare(strict_types=1);

final class Leaf
{
}

final class Branch
{
    public ?Leaf $leaf = null;
    public int|string|null $value = null;
}

final class Root
{
    public ?Branch $branch = null;
}

function leaf(Root $root): Leaf
{
    if (($root->branch->leaf ?? null) instanceof Leaf) {
        return $root->branch->leaf;
    }

    return new Leaf();
}

function number(Root $root): int
{
    if (is_int($root->branch->value ?? null)) {
        return $root->branch->value;
    }

    return 0;
}
