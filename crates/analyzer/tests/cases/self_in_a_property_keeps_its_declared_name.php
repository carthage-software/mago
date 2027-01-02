<?php

declare(strict_types=1);

namespace Some\Space;

/** @template T */
final class NamedTree
{
    public ?self $native = null;

    /** @var self<int>|null */
    public ?self $documented = null;

    /** @var array{child: self<T>} */
    public array $shape;

    public self $hooked {
        get => $this;
    }

    public function __construct(
        public ?self $promoted,
    ) {
        $this->shape = ['child' => $this];
    }
}

/** @param NamedTree<string> $tree */
function read_named_tree(NamedTree $tree): void
{
    \Mago\confirm($tree->native, 'Some\Space\NamedTree<mixed>|null');
    \Mago\confirm($tree->documented, 'Some\Space\NamedTree<int>|null');
    \Mago\confirm($tree->shape, "array{'child': Some\Space\NamedTree<string>}");
    \Mago\confirm($tree->hooked, 'Some\Space\NamedTree<mixed>');
    \Mago\confirm($tree->promoted, 'Some\Space\NamedTree<mixed>|null');
}
