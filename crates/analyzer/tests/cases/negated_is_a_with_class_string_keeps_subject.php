<?php

declare(strict_types=1);

class Foo
{
}

final class Bar extends Foo
{
}

/** @param class-string<Foo> $class */
function name_unless_instance(Foo $object, string $class): string
{
    if (!is_a($object, $class)) {
        $a = $object;

        return get_class($a);
    }

    return '';
}

/**
 * @template T of Foo
 *
 * @param class-string<T> $class
 */
function name_unless_template_instance(Foo $object, string $class): string
{
    if (!is_a($object, $class)) {
        return get_class($object);
    }

    return '';
}

/** @param class-string<Foo> $class */
function name_unless_subclass_string(string $name, string $class): string
{
    if (!is_a($name, $class, true)) {
        return $name;
    }

    return '';
}

name_unless_instance(new Foo(), Bar::class);
name_unless_template_instance(new Foo(), Bar::class);
name_unless_subclass_string(Foo::class, Bar::class);
