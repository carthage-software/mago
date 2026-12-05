<?php

declare(strict_types=1);

final class Foo
{
}

final class Bar
{
}

function as_foo(object $o): Foo
{
    if (is_a(class: Foo::class, object_or_class: $o)) {
        return $o;
    }

    exit(1);
}

/**
 * @param class-string $class
 *
 * @return class-string<Foo>
 */
function subclass_of_foo(string $class): string
{
    if (is_subclass_of(class: Foo::class, object_or_class: $class)) {
        return $class;
    }

    exit(1);
}

/**
 * @param array<string, int> $a
 *
 * @return array{x: int, ...<string, int>}
 */
function with_x(array $a): array
{
    if (array_key_exists(array: $a, key: 'x')) {
        return $a;
    }

    return ['x' => 0];
}

/**
 * @return 'a'|'b'
 */
function a_or_b(string $s): string
{
    if (in_array(strict: true, haystack: ['a', 'b'], needle: $s)) {
        return $s;
    }

    return 'a';
}

function call_foo(Bar $bar): void
{
    if (method_exists(method: 'foo', object_or_class: $bar)) {
        $bar->foo();
    }
}
