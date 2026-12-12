<?php

declare(strict_types=1);

final class StaticClassMap
{
    public const LABELS = [
        StaticClassMapChild::class => 'child',
    ];
}

abstract class StaticClassMapBase
{
    public static function label(): string
    {
        return StaticClassMap::LABELS[static::class];
    }

    /**
     * @param class-string<static> $class
     */
    public static function labelOf(string $class): string
    {
        return StaticClassMap::LABELS[$class];
    }
}

final class StaticClassMapChild extends StaticClassMapBase
{
}
