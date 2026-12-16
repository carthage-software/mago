<?php

declare(strict_types=1);

/**
 * @template T of string|int
 *
 * @param T $value
 */
function filter_template_to_string(mixed $value): string
{
    return filter_var($value);
}

/**
 * @template T
 *
 * @param T $value
 */
function filter_mixed_template(mixed $value): string
{
    // @mago-expect analysis:falsable-return-statement
    // @mago-expect analysis:invalid-return-statement
    return filter_var($value);
}
