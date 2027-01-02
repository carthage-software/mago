<?php

declare(strict_types=1);

interface Marker {}

function echo_an_object(object $value): void
{
    if (method_exists($value, '__toString')) {
        echo $value;
    }
}

function as_stringable(object $value): ?Stringable
{
    return method_exists($value, '__toString') ? $value : null;
}

function marker_as_stringable(Marker $value): ?Stringable
{
    return method_exists($value, '__TOSTRING') ? $value : null;
}

function mixed_as_stringable(mixed $value): ?Stringable
{
    return is_object($value) && method_exists($value, '__toString') ? $value : null;
}

function call_it(object $value): string
{
    return method_exists($value, '__toString') ? $value->__toString() : '';
}

function join_an_object(object $value): string
{
    // @mago-expect analysis:implicit-to-string-cast
    return method_exists($value, '__toString') ? 'a' . $value : '';
}

function join_a_marker(Marker $value): string
{
    // @mago-expect analysis:implicit-to-string-cast
    return method_exists($value, '__toString') ? 'a' . $value : '';
}

function join_a_marker_and_stringable(Marker&Stringable $value): string
{
    // @mago-expect analysis:implicit-to-string-cast
    return 'a' . $value;
}

function another_method(Marker $value): string
{
    // @mago-expect analysis:invalid-operand
    return method_exists($value, 'render') ? 'a' . $value : '';
}

function echo_another_method(object $value): void
{
    if (method_exists($value, 'render')) {
        // @mago-expect analysis:possibly-invalid-argument
        echo $value;
    }
}
