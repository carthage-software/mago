<?php

declare(strict_types=1);

/** @param positive-int|string $x */
function array_key_whole_positive_or_string(int|string $x): void
{
    echo $x;
}

/** @param int|non-empty-string $x */
function array_key_whole_int_or_non_empty(int|string $x): void
{
    echo $x;
}

/** @param 1|'a' $x */
function array_key_whole_literals(int|string $x): void
{
    echo $x;
}

/** @param int|string $x */
function array_key_whole_int_string(int|string $x): void
{
    echo $x;
}

/** @param scalar $x */
function array_key_whole_scalar(mixed $x): void
{
    echo $x;
}

/**
 * @template T of int
 * @template U of string
 * @param T|U $x
 */
function array_key_whole_two_templates(int|string $x): void
{
    echo $x;
}

/** @param array-key $k */
function array_key_whole_calls(int|string $k): void
{
    // @mago-expect analysis:less-specific-argument
    array_key_whole_positive_or_string($k);
    // @mago-expect analysis:less-specific-argument
    array_key_whole_int_or_non_empty($k);
    // @mago-expect analysis:less-specific-argument
    array_key_whole_literals($k);
    array_key_whole_int_string($k);
    array_key_whole_scalar($k);
    array_key_whole_two_templates($k);
}
