<?php

declare(strict_types=1);

class Model {}

class OtherModel extends Model {}

/** @template T of Model */
class Box
{
    /** @param T $value */
    public function __construct(
        private mixed $value,
    ) {}

    /** @param T $value */
    public function set(mixed $value): void
    {
        $this->value = $value;
    }

    /** @return T */
    public function get(): mixed
    {
        return $this->value;
    }
}

/** @template T of Model */
abstract class ModelCollection
{
    /** @return Box<T> */
    abstract public function box(): Box;

    /** @return list<Box<T>> */
    abstract public function boxes(): array;
}

/** @param ModelCollection<*> $collection */
function read(ModelCollection $collection): Model
{
    return $collection->box()->get();
}

/** @param ModelCollection<*> $collection */
function write(ModelCollection $collection): void
{
    // @mago-expect analysis:possibly-invalid-argument
    $collection->box()->set(new OtherModel());
}

/** @param ModelCollection<*> $collection */
function write_nested(ModelCollection $collection): void
{
    // @mago-expect analysis:possibly-invalid-argument
    $collection->boxes()[0]->set(new OtherModel());
}

/** @param ModelCollection<Model> $collection */
function write_invariant(ModelCollection $collection): void
{
    $collection->box()->set(new OtherModel());
}
