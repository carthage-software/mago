<?php

function plus_bool(bool $flag): int
{
    return +$flag;
}

/** @param scalar $value */
function plus_scalar($value): int|float
{
    return +$value;
}

/** @param array-key $key */
function plus_array_key($key): int|float
{
    return +$key;
}

/**
 * @template T of int|null
 *
 * @param T $value
 */
function negate_nullable_int_template($value): int
{
    return -$value;
}

/**
 * @template T of float
 *
 * @param T $value
 */
function negate_float_template($value): float
{
    return -$value;
}
