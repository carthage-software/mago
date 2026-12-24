<?php

declare(strict_types=1);

enum ReflectionEnumSuit: string
{
    case Hearts = 'H';
}

/**
 * @template T of UnitEnum
 *
 * @param ReflectionEnum<T> $enum
 *
 * @return class-string<T>
 */
function reflection_enum_name(ReflectionEnum $enum): string
{
    return $enum->getName();
}

/**
 * @param class-string<ReflectionEnumSuit> $class
 */
function reflection_enum_expects_suit_class(string $class): string
{
    return $class;
}

/**
 * @throws ReflectionException
 */
function reflection_enum_is_generic(): string
{
    return reflection_enum_expects_suit_class(reflection_enum_name(new ReflectionEnum(ReflectionEnumSuit::class)));
}

/**
 * @param class-string $class
 *
 * @throws ReflectionException
 */
function reflection_enum_of_any_class_name(string $class): bool
{
    return new ReflectionEnum($class)->hasCase('Hearts');
}
