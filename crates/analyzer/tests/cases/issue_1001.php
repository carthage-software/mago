<?php

declare(strict_types=1);

namespace Issue1001;

interface Shape
{
    public static function sides(): int;
}

/** @param class-string<Shape> $class */
function unchecked(string $class): int
{
    return $class::sides(); // @mago-expect analysis:possibly-static-access-on-interface
}

/** @param class-string<Shape> $class */
function checked_by_class_exists(string $class): int
{
    \assert(\class_exists($class));

    return $class::sides();
}

/** @param class-string<Shape> $class */
function checked_by_enum_exists(string $class): int
{
    \assert(\enum_exists($class));

    return $class::sides();
}

/** @param class-string<Shape> $class */
function checked_by_interface_exists(string $class): int
{
    \assert(!\interface_exists($class));

    return $class::sides();
}

/** @param class-string<Shape> $class */
function checked_in_one_branch(string $class): int
{
    if (\class_exists($class)) {
        \Mago\confirm($class, 'class-or-enum-string<Issue1001\Shape>');
        if (\enum_exists($class)) {
            \Mago\confirm($class, 'enum-string<Issue1001\Shape>');
        }
    }

    \Mago\confirm($class, 'class-string<Issue1001\Shape>');

    return $class::sides(); // @mago-expect analysis:possibly-static-access-on-interface
}
