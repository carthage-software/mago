<?php

declare(strict_types=1);

final class Box
{
    public const C = 1;
    public static int $s = 2;

    public static function make(): int
    {
        return 3;
    }
}

/**
 * @return Box|null
 *
 * @ignore-nullable-return
 */
function box(): ?Box
{
    return new Box();
}

/**
 * @return null
 *
 * @ignore-nullable-return
 */
function nothing()
{
    return null;
}

function read_constant(): int
{
    return box()::C;
}

function read_property(): int
{
    return box()::$s;
}

function call_method(): int
{
    return box()::make();
}

function constant_null(): mixed
{
    return nothing()::C;
}

echo read_constant(), read_property(), call_method();
