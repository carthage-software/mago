<?php

declare(strict_types=1);

namespace ClassNameKeys;

class Base {}

final class Node extends Base
{
    /** @var array{self::class: int, parent::class?: string} */
    public array $shape = [self::class => 1, parent::class => 'x'];

    /** @var array{Node::class: int} */
    public array $named = [Node::class => 1];

    /** @var self::class */
    public string $name = self::class;

    /** @return array{parent::class: int} */
    public function up(): array
    {
        return [parent::class => 1];
    }

    /** @return parent::class */
    public function upName(): string
    {
        return parent::class;
    }
}

/** @param array{Node::class: int, Base::class?: string} $shape */
function read_class_name_keys(array $shape): int
{
    echo $shape[Base::class] ?? 'none';

    return $shape[Node::class];
}

/** @param array{'ClassNameKeys\Node': int} $shape */
function read_literal_keys(array $shape): int
{
    return $shape[Node::class];
}

/** @param 'ClassNameKeys\Node'|'ClassNameKeys\Base' $name */
function literal_name(string $name): int
{
    return [Node::class => 1, Base::class => 2][$name];
}

$node = new Node();
echo read_class_name_keys($node->shape);
echo read_literal_keys($node->named);
echo $node->up()[Base::class];
echo literal_name($node->name);
echo literal_name($node->upName());
read_class_name_keys([Base::class => 'x']); // @mago-expect analysis:possibly-invalid-argument
