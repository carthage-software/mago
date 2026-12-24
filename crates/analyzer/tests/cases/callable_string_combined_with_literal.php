<?php

declare(strict_types=1);

/**
 * @param callable-string $function
 *
 * @return callable-string|'fallback'
 */
function callable_string_then_literal(string $function, bool $flag): string
{
    return $flag ? $function : 'fallback';
}

/**
 * @param callable-string $function
 *
 * @return callable-string|'fallback'
 */
function literal_then_callable_string(string $function, bool $flag): string
{
    return $flag ? 'fallback' : $function;
}

/**
 * @param callable-string $function
 *
 * @return callable-string
 */
function callable_string_or_unknown_literal(string $function, bool $flag): string
{
    // @mago-expect analysis:invalid-return-statement
    return $flag ? $function : 'no_such_function';
}
