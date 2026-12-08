<?php

declare(strict_types=1);

/**
 * @template T of Stringable
 *
 * @param T $value
 */
function of_bound($value): string
{
    // @mago-expect analysis:implicit-to-string-cast
    return $value . 'x';
}

/**
 * @template T of Stringable|int
 *
 * @param T $value
 */
function of_union_bound($value): string
{
    // @mago-expect analysis:implicit-to-string-cast
    return 'x' . $value;
}

/**
 * @template T of object
 *
 * @param T&Stringable $value
 */
function of_intersection($value): string
{
    // @mago-expect analysis:implicit-to-string-cast
    return 'x' . $value;
}

/**
 * @template T of object
 *
 * @param T $value
 */
function of_object($value): string
{
    // @mago-expect analysis:invalid-operand
    return 'x' . $value;
}
