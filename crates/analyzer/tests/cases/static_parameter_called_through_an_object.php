<?php

declare(strict_types=1);

/** @template TValue */
class StaticThroughObjectBag
{
    /** @param list<TValue> $items */
    final public function __construct(protected array $items = []) {}

    /**
     * @template V
     * @param list<V>|static<V> $value
     * @return list<V>
     */
    public static function unwrap(mixed $value): array
    {
        return $value instanceof self ? $value->items : $value;
    }

    /** @param static $other */
    public static function accept(mixed $other): void {}

    /** @param static $other */
    public function merge(mixed $other): void {}

    public static function make(): static
    {
        return new static();
    }
}

/**
 * @param StaticThroughObjectBag<string> $bag
 * @param class-string<StaticThroughObjectBag<string>> $class
 */
function static_through_object(StaticThroughObjectBag $bag, string $class): void
{
    \Mago\confirm($bag::unwrap($bag), 'list<string>');
    $bag::accept($bag);
    $bag->merge($bag);
    $class::accept($bag);
    $bag::accept($bag::make());

    // @mago-expect analysis:invalid-argument
    $bag->merge(new ArrayObject());
    // @mago-expect analysis:invalid-argument
    $bag::accept(new ArrayObject());
}
