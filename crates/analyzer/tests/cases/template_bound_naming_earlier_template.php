<?php

declare(strict_types=1);

class Model {}

/**
 * @template A
 * @template B of Closure(A): void
 */
final class Pair
{
    /**
     * @param A $first
     * @param B $second
     */
    public function __construct(
        public mixed $first,
        public Closure $second,
    ) {}
}

/** @template T of Model */
final class BoundedHolder
{
    /** @var Pair<T, Closure(T): void>|null */
    public ?Pair $pair = null;

    // @mago-expect analysis:invalid-template-parameter
    /** @var Pair<T, Closure(int): void>|null */
    public ?Pair $wrong = null;
}

/** @template T */
final class UnboundedHolder
{
    /** @var Pair<T, Closure(T): void>|null */
    public ?Pair $pair = null;
}

final class ConcreteHolder
{
    /** @var Pair<Model, Closure(Model): void>|null */
    public ?Pair $pair = null;

    // @mago-expect analysis:invalid-template-parameter
    /** @var Pair<Model, Closure(string): void>|null */
    public ?Pair $wrong = null;
}
