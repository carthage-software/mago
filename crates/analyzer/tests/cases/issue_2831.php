<?php

declare(strict_types=1);

final class Helper
{
    public static function build(): string
    {
        return "built";
    }
}

/** @mixin Order */
trait Order1Trait
{
}

/** @mixin Order */
trait Order2Trait
{
}

/** @mixin Order */
trait Order3Trait
{
}

/** @mixin Order */
trait Order4Trait
{
}

/** @mixin Order */
trait Order5Trait
{
}

/** @mixin Order */
trait Order6Trait
{
}

/** @mixin Order */
trait Order7Trait
{
}

/** @mixin Order */
trait Order8Trait
{
}

/** @mixin Order */
trait Order9Trait
{
}

/** @mixin Order */
trait Order10Trait
{
}

/** @mixin Helper */
class Order
{
    use Order1Trait;
    use Order2Trait;
    use Order3Trait;
    use Order4Trait;
    use Order5Trait;
    use Order6Trait;
    use Order7Trait;
    use Order8Trait;
    use Order9Trait;
    use Order10Trait;

    /** @param list<mixed> $arguments */
    public static function __callStatic(string $name, array $arguments): mixed
    {
        return null;
    }
}

function probe(): string
{
    Order::forwarded();

    return Order::build();
}

function missing(): void
{
    Helper::missing();
}
