<?php

declare(strict_types=1);

class UnreadableMixinBuilder
{
    public static string $count = '';

    public string $from {
        set {
            echo $value;
        }
    }
}

/**
 * @mixin UnreadableMixinBuilder
 */
final class UnreadableMixinCar
{
    public function __get(string $name): int
    {
        return strlen($name);
    }
}

function unreadable_mixin_property_is_read_through_the_getter(UnreadableMixinCar $car): int
{
    return $car->from + $car->count;
}
