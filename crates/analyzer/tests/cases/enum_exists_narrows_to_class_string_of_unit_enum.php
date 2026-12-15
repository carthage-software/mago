<?php

declare(strict_types=1);

interface EnumExistsTranslatable {}

/** @param class-string<EnumExistsTranslatable&UnitEnum> $class */
function enum_exists_takes_translatable_enum(string $class): string
{
    return $class;
}

/** @param class-string<UnitEnum> $class */
function enum_exists_takes_unit_enum(string $class): string
{
    return $class;
}

function enum_exists_then_is_a(string $class): string
{
    if (enum_exists($class) && is_a($class, EnumExistsTranslatable::class, true)) {
        return enum_exists_takes_translatable_enum($class);
    }

    return '';
}

function is_a_then_enum_exists(string $class): string
{
    if (is_a($class, EnumExistsTranslatable::class, true) && enum_exists($class)) {
        return enum_exists_takes_translatable_enum($class);
    }

    return '';
}

function enum_exists_alone(string $class): string
{
    if (enum_exists($class)) {
        return enum_exists_takes_unit_enum($class);
    }

    return '';
}
