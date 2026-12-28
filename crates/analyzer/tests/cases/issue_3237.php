<?php

declare(strict_types=1);

namespace Issue3237;

/**
 * @template TEntity of object
 */
interface Controller
{
    /**
     * @return class-string<TEntity>
     */
    public static function entityFqcn(): string;
}

final class Repository
{
    /**
     * @template T of object
     *
     * @param class-string<T> $className
     *
     * @return T|null
     */
    public function find(string $className): object|null
    {
        return null;
    }
}

/**
 * @template TEntity of object
 * @template TController of Controller<TEntity>
 */
abstract class TestCase
{
    /**
     * @return TController
     */
    abstract protected function controller(): Controller;

    /**
     * @return TEntity|null
     */
    public function findEntity(Repository $repository): object|null
    {
        return $repository->find($this->controller()::entityFqcn());
    }
}

final class User {}

/**
 * @param Controller<User> $object
 * @param class-string<Controller<User>> $class
 * @param Controller<User>&\Countable $both
 *
 * @return list<class-string<User>>
 */
function through_the_receiver(Controller $object, string $class, Controller $both): array
{
    // @mago-expect analysis:possibly-static-access-on-interface
    return [$object::entityFqcn(), $class::entityFqcn(), $both::entityFqcn()];
}

/**
 * @template T
 */
final class Box
{
    /**
     * @param T $value
     */
    public function __construct(
        public mixed $value,
    ) {}

    /**
     * @param T $value
     *
     * @return self<T>
     */
    public static function of(mixed $value): self
    {
        return new self($value);
    }
}

/**
 * @param Box<int> $box
 *
 * @return Box<string>
 */
function argument_decides(Box $box, string $value): Box
{
    return $box::of($value);
}
