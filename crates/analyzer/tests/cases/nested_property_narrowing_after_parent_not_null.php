<?php

declare(strict_types=1);

final class Inner
{
    public string $name = '';
}

final class Outer
{
    public ?Inner $inner = null;
}

function class_properties(Outer $outer): int
{
    // @mago-expect analysis:possibly-null-property-access
    if ($outer->inner->name !== '') {
        if ($outer->inner !== null) {
            return strlen($outer->inner->name);
        }
    }

    return 0;
}

/** @param object{inner: ?object{name: string}} $outer */
function shape_properties(object $outer): int
{
    // @mago-expect analysis:possibly-null-property-access
    if ($outer->inner->name !== '') {
        if ($outer->inner !== null) {
            return strlen($outer->inner->name);
        }
    }

    return 0;
}

final class NullableInner
{
    public ?string $name = null;
}

final class NullableOuter
{
    public ?NullableInner $inner = null;
}

function nullable_property(NullableOuter $outer): int
{
    // @mago-expect analysis:possibly-null-property-access
    if ($outer->inner->name !== '') {
        if ($outer->inner !== null) {
            // @mago-expect analysis:possibly-null-argument
            return strlen($outer->inner->name);
        }
    }

    return 0;
}
