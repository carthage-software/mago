<?php

declare(strict_types=1);

/**
 * @param class-string $class
 *
 * @return non-empty-string
 */
function sprintf_of_a_class_string(string $class): string
{
    return sprintf('%s', $class);
}

/**
 * @param int|non-empty-string|true $value
 *
 * @return non-empty-string
 */
function sprintf_of_a_union_that_never_prints_empty(int|string|bool $value): string
{
    return sprintf('%s', $value);
}

/**
 * @return non-empty-string
 */
function sprintf_of_a_float(float $value): string
{
    return sprintf('%s', $value);
}

/**
 * @return non-empty-string
 */
function sprintf_of_a_bool_may_print_empty(bool $value): string
{
    // @mago-expect analysis:invalid-return-statement
    return sprintf('%s', $value);
}
