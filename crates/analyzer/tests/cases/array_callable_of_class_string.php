<?php

declare(strict_types=1);

class ArrayCallableFactory
{
    public static function make(): int
    {
        return 1;
    }

    public function viaStatic(): int
    {
        return array_callable_take([static::class, 'make']) + array_callable_take([$this::class, 'make']);
    }
}

/** @param callable(): int $c */
function array_callable_take(callable $c): int
{
    return $c();
}

/** @param class-string<ArrayCallableFactory> $class */
function array_callable_of_class_string(string $class): int
{
    $closure = Closure::fromCallable([$class, 'make']);

    return array_callable_take([$class, 'make']) + $closure() + call_user_func([$class, 'make']);
}

/** @param class-string<ArrayCallableFactory> $class */
function array_callable_of_missing_method(string $class): void
{
    array_callable_take([$class, 'missing']);
}
