<?php

declare(strict_types=1);

final class A
{
    public function a(): int
    {
        return 1;
    }

    public function b(): string
    {
        return '';
    }

    public static function s(): float
    {
        return 1.0;
    }

    public static function t(): bool
    {
        return true;
    }
}

function take(callable $c): void
{
    $c();
}

/** @param 'a'|'b' $name */
function call_instance(A $a, string $name): int|string
{
    return [$a, $name]();
}

/** @param 's'|'t' $name */
function call_static(string $name): float|bool
{
    return [A::class, $name]();
}

/** @param 'a'|'b' $name */
function pass(A $a, string $name): int|string
{
    take([$a, $name]);

    return call_user_func([$a, $name]);
}
