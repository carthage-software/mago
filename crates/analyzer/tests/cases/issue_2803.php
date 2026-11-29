<?php

declare(strict_types=1);

final class Issue2803Foo
{
    public function bar(): void
    {
    }
}

/** @template TInterface of object */
interface Issue2803Contract
{
    /** @param TInterface $value */
    public function handle(object $value): void;
}

/** @template TParent of object */
abstract class Issue2803ParentClass
{
    /** @param TParent $value */
    abstract public function handle(object $value): void;
}

/**
 * @template T of object
 * @extends Issue2803ParentClass<T>
 * @implements Issue2803Contract<T>
 */
abstract class Issue2803Base extends Issue2803ParentClass implements Issue2803Contract
{
}

/** @extends Issue2803Base<Issue2803Foo> */
final class Issue2803Both extends Issue2803Base
{
    #[Override]
    public function handle(object $value): void
    {
        $value->bar();
    }
}

/** @extends Issue2803ParentClass<Issue2803Foo> */
final class Issue2803OnlyParent extends Issue2803ParentClass
{
    #[Override]
    public function handle(object $value): void
    {
        $value->bar();
    }
}

/** @implements Issue2803Contract<Issue2803Foo> */
final class Issue2803OnlyInterface implements Issue2803Contract
{
    #[Override]
    public function handle(object $value): void
    {
        $value->bar();
    }
}
