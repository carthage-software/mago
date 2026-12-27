<?php

declare(strict_types=1);

namespace Issue1389;

interface MyInterface {}

/** @param class-string<MyInterface> $class */
function unchecked(string $class): MyInterface
{
    return new $class(); // @mago-expect analysis:unsafe-instantiation
}

/** @param class-string<MyInterface> $class */
function guarded_against_interfaces(string $class): MyInterface
{
    if (interface_exists($class)) {
        exit("Cannot instantiate interface: {$class}");
    }

    return new $class();
}

/** @param class-string<MyInterface> $class */
function guarded_by_class(string $class): MyInterface
{
    if (!class_exists($class)) {
        exit("Not a class: {$class}");
    }

    return new $class();
}

/**
 * @template T of MyInterface
 * @param class-string<T> $class
 * @return T
 */
function guarded_template(string $class): MyInterface
{
    if (interface_exists($class)) {
        exit("Cannot instantiate interface: {$class}");
    }

    return new $class();
}
