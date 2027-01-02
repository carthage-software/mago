<?php

declare(strict_types=1);

interface AnyClassShape {}

enum AnyClassSuit
{
    case Hearts;
}

/** @param class-string<*> $class */
function any_class(string $class): void
{
    \Mago\confirm($class, 'class-string');
}

/** @param class-string<mixed> $class */
function any_class_of_mixed(string $class): void
{
    \Mago\confirm($class, 'class-string');
}

/** @param interface-string<*> $name */
function any_interface(string $name): void
{
    \Mago\confirm($name, 'interface-string');
}

/** @param enum-string<*> $name */
function any_enum(string $name): void
{
    \Mago\confirm($name, 'enum-string');
}

/** @param trait-string<*> $name */
function any_trait(string $name): void
{
    \Mago\confirm($name, 'trait-string');
}

function any_class_calls(): void
{
    any_class(AnyClassShape::class);
    any_class_of_mixed(AnyClassSuit::class);
    any_interface(AnyClassShape::class);
    any_enum(AnyClassSuit::class);
}
