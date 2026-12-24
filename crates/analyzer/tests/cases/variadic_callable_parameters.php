<?php

declare(strict_types=1);

function variadic_callable_parameters_sum(int ...$numbers): int
{
    return array_sum($numbers);
}

/**
 * @param callable(int, string): int $callback
 */
function variadic_callable_parameters_int_string(callable $callback): void
{
}

/**
 * @param callable(int, int): int $callback
 */
function variadic_callable_parameters_int_int(callable $callback): void
{
}

/**
 * @param callable(): int $callback
 */
function variadic_callable_parameters_none(callable $callback): void
{
}

// @mago-expect analysis:invalid-argument
variadic_callable_parameters_int_string(variadic_callable_parameters_sum(...));
// @mago-expect analysis:possibly-invalid-argument
variadic_callable_parameters_int_string('variadic_callable_parameters_sum');
// @mago-expect analysis:invalid-argument
variadic_callable_parameters_int_string(static fn(int ...$numbers): int => array_sum($numbers));

variadic_callable_parameters_int_int(variadic_callable_parameters_sum(...));
variadic_callable_parameters_int_int('variadic_callable_parameters_sum');
variadic_callable_parameters_none(variadic_callable_parameters_sum(...));
