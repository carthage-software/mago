<?php

declare(strict_types=1);

/** @param interface-string<Countable> $name */
function class_like_kinds_take_countable_interface(string $name): void
{
    echo $name;
}

/** @param enum-string<UnitEnum> $name */
function class_like_kinds_take_unit_enum(string $name): void
{
    echo $name;
}

/** @param interface-string $name */
function class_like_kinds_take_interface(string $name): void
{
    echo $name;
}

/** @param interface-string&class-string<Countable> $name */
function class_like_kinds_interface_of_countable(string $name): void
{
    class_like_kinds_take_countable_interface($name);
}

/** @param class-string<UnitEnum>&enum-string $name */
function class_like_kinds_enum_of_unit_enum(string $name): void
{
    class_like_kinds_take_unit_enum($name);
}

/** @param class-string&interface-string $name */
function class_like_kinds_interface(string $name): void
{
    class_like_kinds_take_interface($name);
}
