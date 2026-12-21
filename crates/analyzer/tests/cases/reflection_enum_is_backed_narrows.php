<?php

declare(strict_types=1);

/**
 * @param class-string<BackedEnum> $_class
 */
function reflection_enum_takes_backed_class(string $_class): void
{
}

/**
 * @param class-string<UnitEnum> $class
 *
 * @throws ReflectionException
 */
function reflection_enum_is_backed(string $class): void
{
    $reflection = new ReflectionEnum($class);
    if ($reflection->isBacked()) {
        reflection_enum_takes_backed_class($reflection->getName());
        reflection_enum_takes_backed_class($reflection->name);

        foreach ($reflection->getCases() as $case) {
            echo $case->getBackingValue();
        }

        echo $reflection->getBackingType()->getName();
    }
}
