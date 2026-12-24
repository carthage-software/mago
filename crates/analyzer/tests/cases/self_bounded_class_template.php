<?php

/** @template T of SelfBoundedModel<T> */
abstract class SelfBoundedModel
{
    /** @param T $other */
    abstract public function is(SelfBoundedModel $other): bool;
}

/** @template M of SelfBoundedModel<M> */
final class SelfBoundedRepository
{
    /** @var array<int, M> */
    private array $models = [];

    /** @param M $model */
    public function add(int $id, SelfBoundedModel $model): void
    {
        $this->models[$id] = $model;
    }

    /** @return ?M */
    public function get(int $id): ?SelfBoundedModel
    {
        return $this->models[$id] ?? null;
    }
}

/** @template T of Countable */
interface SelfBoundedBox
{
    /** @return T */
    public function get(): Countable;
}

/** @template M of SelfBoundedBox<M&Countable> */
interface SelfBoundedBoxRepository
{
    /** @param M $box */
    public function add(SelfBoundedBox $box): void;

    /** @param class-string<M> $class */
    public function find(string $class): void;
}

/**
 * @template Q of SelfBoundedBox<Q&Countable>
 *
 * @param Q $box
 */
function self_bounded_function_template(SelfBoundedBox $box): Countable
{
    return $box->get();
}
