<?php

declare(strict_types=1);

class Node
{
}

final class LeafNode extends Node
{
}

/**
 * @template T of Node
 */
final class Checker
{
    /**
     * @param T $node
     */
    public function __construct(
        private Node $node,
    ) {}

    /**
     * @return T
     */
    public function get(): Node
    {
        return $this->node;
    }
}

/**
 * @template T
 */
final class Holder
{
    /**
     * @param T $value
     */
    public function __construct(
        private mixed $value,
    ) {}

    /**
     * @return T
     */
    public function get(): mixed
    {
        return $this->value;
    }
}

function needs_node(Node $node): void
{
}

/**
 * @param Checker<contravariant LeafNode> $contravariant
 * @param Checker<*> $star
 */
function bounded(Checker $contravariant, Checker $star): void
{
    needs_node($contravariant->get());
    needs_node($star->get());
}

/**
 * @param Holder<*> $star
 */
function unbounded(Holder $star): void
{
    // @mago-expect analysis:mixed-argument
    needs_node($star->get());
}

/**
 * @template T of array{a: int, b: int}
 */
final class Keys
{
    /**
     * @template K of key-of<T>
     *
     * @param K $key
     */
    public function key(string $key): void
    {
    }
}

/**
 * @param Keys<contravariant array{a: int, b: int}> $contravariant
 * @param Keys<*> $star
 */
function keys(Keys $contravariant, Keys $star): void
{
    $contravariant->key('a');
    $star->key('a');
}
