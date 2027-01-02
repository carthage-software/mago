<?php

declare(strict_types=1);

/**
 * @method static void take(self $item)
 * @method parent up(parent $above)
 */
trait Tags
{
    public static function __callStatic(string $name, array $arguments): mixed
    {
        return null;
    }

    public function __call(string $name, array $arguments): mixed
    {
        return new Base();
    }

    public function own(self $item): void {}

    /** @param list<self> $items */
    public function each(array $items): void {}

    public function above(parent $item): void {}

    /** @param callable(self): void $callback */
    public function with(callable $callback): void {}
}

class Base {}

class Item extends Base
{
    use Tags;
}

final class Child extends Item {}

function through_a_subclass(Child $child, Item $item, Base $base): void
{
    $child->own($item);
    $child->each([$item]);
    $child->above($base);
    $child->up($base);
    Child::take($item);
    [$child, 'own']($item);
    $child->with(function ($value): void {
        \Mago\confirm($value, 'Item');
    });

    // @mago-expect analysis:less-specific-argument
    $child->own($base);
}
