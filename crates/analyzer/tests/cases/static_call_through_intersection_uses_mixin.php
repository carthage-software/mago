<?php

declare(strict_types=1);

final class Helpers
{
    public static function label(): string
    {
        return '';
    }
}

interface Tagged {}

/** @mixin Helpers */
class Host
{
    /** @param list<mixed> $arguments */
    public static function __callStatic(string $name, array $arguments): int
    {
        return 1;
    }
}

/** @param class-string<Tagged&Host> $class */
function through_class_string(string $class): string
{
    return $class::label();
}

function through_object(Tagged&Host $object): string
{
    return $object::label();
}
