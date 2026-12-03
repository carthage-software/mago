<?php

declare(strict_types=1);

/** @param Closure(int):int $callback */
function accept(Closure $callback): int
{
    return $callback(42);
}

function variadic(int $value, mixed ...$args): int
{
    return $value;
}

function optional(int $value, mixed $extra = null): int
{
    return $value;
}

function required(int $value, mixed $extra): int
{
    return $value;
}

final class Handler
{
    public function handle(int $value, string ...$tags): int
    {
        return $value;
    }
}

function variadic_function_callable(): int
{
    return accept(variadic(...));
}

function variadic_closure(): int
{
    return accept(static fn(int $value, int ...$numbers): int => $value);
}

function variadic_method_callable(Handler $handler): int
{
    return accept($handler->handle(...));
}

function optional_function_callable(): int
{
    return accept(optional(...));
}

function required_function_callable(): int
{
    /** @mago-expect analysis:possibly-invalid-argument */
    return accept(required(...));
}
