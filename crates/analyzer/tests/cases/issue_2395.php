<?php

declare(strict_types=1);

/**
 * @template-covariant T of object
 */
final class ObjectProphecy
{
    /**
     * @param T $value
     */
    public function __construct(
        private object $value,
    ) {}

    /**
     * @template U of object
     *
     * @param class-string<U> $interface
     *
     * @return $this
     *
     * @phpstan-this-out static<T&U>
     */
    public function willImplement(string $interface): static
    {
        return $this;
    }

    /**
     * @return T
     */
    public function reveal(): object
    {
        return $this->value;
    }
}

/**
 * @template T
 */
final class Collection
{
    /**
     * @param list<T> $items
     */
    public function __construct(
        private array $items,
    ) {}

    /**
     * @template U
     *
     * @param U $value
     *
     * @this-out Collection<T|U>
     */
    public function add(mixed $value): void
    {
    }

    /**
     * @return list<T>
     */
    public function all(): array
    {
        return $this->items;
    }
}

class Foo {}

interface Bar
{
    public function bar(): int;
}

/**
 * @param ObjectProphecy<Foo> $prophecy
 */
function narrowed(ObjectProphecy $prophecy): int
{
    $prophecy->willImplement(Bar::class);

    return $prophecy->reveal()->bar();
}

/**
 * @param ObjectProphecy<Foo>|null $prophecy
 */
function nullsafe(?ObjectProphecy $prophecy): int
{
    $prophecy?->willImplement(Bar::class);

    return $prophecy->reveal()->bar();
}

/**
 * @param Collection<int> $collection
 *
 * @return list<int>
 */
function widened(Collection $collection): array
{
    $collection->add('hello');

    return $collection->all();
}
