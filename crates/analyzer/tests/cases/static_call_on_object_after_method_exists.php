<?php

declare(strict_types=1);

class StaticCallGuardBase {}

final class StaticCallGuardChild extends StaticCallGuardBase
{
    public static function describe(): string
    {
        return 'child';
    }
}

function static_call_guard(StaticCallGuardBase $value): string
{
    if (method_exists($value, 'describe')) {
        return (string) $value::describe();
    }

    return 'none';
}
