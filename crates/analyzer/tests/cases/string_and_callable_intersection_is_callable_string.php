<?php

declare(strict_types=1);

/**
 * @param callable-string $callable
 */
function string_and_callable_needs_callable_string(string $callable): string
{
    return $callable;
}

/**
 * @param string&callable $callable
 */
function string_and_callable_intersection_is_callable_string(string $callable): string
{
    return string_and_callable_needs_callable_string($callable);
}

/**
 * @param callable&non-empty-string $callable
 */
function callable_and_non_empty_string_intersection_is_callable_string(string $callable): string
{
    return string_and_callable_needs_callable_string($callable);
}
