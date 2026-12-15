<?php

declare(strict_types=1);

/** @property-read string $value */
abstract class IntersectionMagicHolder
{
    public function __get(string $_name): mixed
    {
        return '';
    }
}

interface IntersectionHookedValue
{
    public int $value { get; }
}

function intersection_class_first(IntersectionMagicHolder&IntersectionHookedValue $holder): int
{
    return $holder->value;
}

function intersection_interface_first(IntersectionHookedValue&IntersectionMagicHolder $holder): int
{
    return $holder->value;
}

function intersection_magic_alone(IntersectionMagicHolder $holder): string
{
    return $holder->value;
}
