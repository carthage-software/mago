<?php

declare(strict_types=1);

/**
 * @param callable(int, int...): bool $callback
 */
function builtin_name_takes_variadic(callable $callback): void
{
    $callback(1, 2);
}

/**
 * @param callable(int, int): void $callback
 */
function builtin_name_takes_two(callable $callback): void
{
    $callback(1, 2);
}

function builtin_name_user_function(int $first): bool
{
    return $first > 0;
}

function builtin_name_user_void(int $first): void
{
    echo $first;
}

// @mago-expect analysis:possibly-invalid-argument
builtin_name_takes_variadic('is_int');
builtin_name_takes_variadic('builtin_name_user_function');
builtin_name_takes_two('var_dump');
builtin_name_takes_two('builtin_name_user_void');
