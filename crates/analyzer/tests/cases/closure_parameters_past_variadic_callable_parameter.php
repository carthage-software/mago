<?php

declare(strict_types=1);

/**
 * @param Closure(int...): bool $callback
 */
function closure_past_variadic_take_any(Closure $callback): void
{
    $callback(1, 2);
}

/**
 * @param Closure(string, int...): bool $callback
 */
function closure_past_variadic_take_mixed(Closure $callback): void
{
    $callback('a', 2, 3);
}

function closure_parameters_past_variadic_callable_parameter(): void
{
    closure_past_variadic_take_any(function ($first, $second): bool {
        return $first > $second;
    });

    closure_past_variadic_take_any(fn($first, $second): bool => $first > $second);

    closure_past_variadic_take_mixed(function ($name, $first, $second): bool {
        return strlen($name) > $first + $second;
    });
}
