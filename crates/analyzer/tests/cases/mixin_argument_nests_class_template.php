<?php

declare(strict_types=1);

class Post {}

/**
 * @template A
 * @template B
 */
final class Pair
{
    /**
     * @param A $first
     * @param B $second
     */
    public function __construct(
        public mixed $first,
        public mixed $second,
    ) {}
}

/** @template T */
class Box
{
    /** @param T $value */
    public function __construct(
        private mixed $value,
    ) {}

    /** @return T */
    public function first(): mixed
    {
        return $this->value;
    }
}

/**
 * @template T of Post
 *
 * @mixin Box<Pair<T, int>>
 */
class Pairs
{
    /** @param list<mixed> $arguments */
    public function __call(string $name, array $arguments): mixed
    {
        return null;
    }
}

/**
 * @param Pairs<Post> $pairs
 *
 * @return Pair<Post, int>
 */
function first_pair(Pairs $pairs): Pair
{
    return $pairs->first();
}
