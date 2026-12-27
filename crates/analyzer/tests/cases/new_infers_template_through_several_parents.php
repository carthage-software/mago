<?php

namespace NewInfersTemplateThroughSeveralParents;

/** @template T */
interface Coll
{
    /** @return T */
    public function first(): mixed;
}

/**
 * @template T
 * @implements Coll<T>
 */
abstract class Base implements Coll
{
    /** @param non-empty-list<T> $items */
    public function __construct(
        protected array $items,
    ) {}

    public function first(): mixed
    {
        return $this->items[0];
    }
}

/**
 * @template T
 * @extends Base<T>
 */
class Mid extends Base {}

/**
 * @template U
 * @extends Mid<U>
 */
class Leaf extends Mid {}

/**
 * @template W
 * @extends Leaf<W>
 */
final class Tip extends Leaf {}

\Mago\confirm((new Mid([1]))->first(), 'int');
\Mago\confirm((new Leaf([1]))->first(), 'int');
\Mago\confirm((new Tip([1]))->first(), 'int');
