<?php

declare(strict_types=1);

/**
 * @template-covariant T of object
 */
final class ThisOutReturnProphecy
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
 * @template TValue
 */
final class ThisOutReturnPager
{
    /**
     * @param list<TValue> $items
     */
    public function __construct(
        public array $items,
    ) {}

    /**
     * @template TMapValue
     *
     * @param callable(TValue): TMapValue $callback
     *
     * @return $this
     *
     * @phpstan-this-out static<TMapValue>
     */
    public function through(callable $callback): static
    {
        return $this;
    }
}

class ThisOutReturnFoo {}

interface ThisOutReturnBar
{
    public function bar(): int;
}

/**
 * @param ThisOutReturnProphecy<ThisOutReturnFoo> $prophecy
 */
function this_out_chained(ThisOutReturnProphecy $prophecy): int
{
    return $prophecy->willImplement(ThisOutReturnBar::class)->reveal()->bar();
}

/**
 * @param ThisOutReturnProphecy<ThisOutReturnFoo> $prophecy
 */
function this_out_assigned(ThisOutReturnProphecy $prophecy): int
{
    $revealed = $prophecy->willImplement(ThisOutReturnBar::class);

    return $revealed->reveal()->bar();
}

/**
 * @param ThisOutReturnPager<int> $pager
 *
 * @return ThisOutReturnPager<string>
 */
function this_out_widening_is_not_applied(ThisOutReturnPager $pager): ThisOutReturnPager
{
    // @mago-expect analysis:invalid-return-statement
    return $pager->through(static fn(int $item): string => (string) $item);
}
