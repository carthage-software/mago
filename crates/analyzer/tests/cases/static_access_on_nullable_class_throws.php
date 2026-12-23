<?php

declare(strict_types=1);

final class StaticAccessOnNullableClass
{
    public static int $count = 1;

    public static function count(): int
    {
        return self::$count;
    }
}

final class StaticAccessOnNullableHolder
{
    public ?StaticAccessOnNullableClass $inner = null;
}

function static_property_on_nullable_class(?StaticAccessOnNullableClass $class): int
{
    // @mago-expect analysis:possibly-null-property-access
    return $class::$count;
}

function static_method_on_nullable_class(?StaticAccessOnNullableClass $class): int
{
    // @mago-expect analysis:possibly-null-property-access
    return $class::count();
}

function static_property_through_nullsafe(?StaticAccessOnNullableHolder $holder): ?int
{
    // @mago-expect analysis:possibly-null-property-access
    return $holder?->inner::$count;
}
