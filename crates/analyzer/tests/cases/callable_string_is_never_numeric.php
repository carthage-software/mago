<?php

declare(strict_types=1);

/**
 * @param numeric-string $value
 */
function callable_string_is_never_numeric_take(string $value): void
{
    echo $value;
}

function callable_string_is_never_numeric_take_int(int $value): void
{
    echo $value;
}

/**
 * @param callable-string|int $value
 */
function callable_string_is_never_numeric(string|int $value): void
{
    if (is_numeric($value)) {
        callable_string_is_never_numeric_take_int($value);
    }
}

/**
 * @param callable-string $name
 */
function callable_string_never_narrows_to_numeric(string $name): void
{
    if (is_numeric($name)) {
        // @mago-expect analysis:docblock-type-contradiction
        callable_string_is_never_numeric_take($name);
    }
}
