<?php

declare(strict_types=1);

enum TemplateBoundSuit
{
    case Hearts;
    case Spades;
}

/**
 * @template T of TemplateBoundSuit
 * @template U of int
 *
 * @param T $suit
 * @param U $number
 *
 * @return TemplateBoundSuit::Hearts|TemplateBoundSuit::Spades|U
 */
function template_bound_every_case(TemplateBoundSuit $suit, int $number): TemplateBoundSuit|int
{
    return $suit;
}

/**
 * @template T of TemplateBoundSuit
 * @template U of int
 *
 * @param T $suit
 * @param U $number
 *
 * @return TemplateBoundSuit::Hearts|U
 */
function template_bound_missing_case(TemplateBoundSuit $suit, int $number): TemplateBoundSuit|int
{
    // @mago-expect analysis:invalid-return-statement
    return $suit;
}

/**
 * @template U of object
 * @template T of U|null
 *
 * @param T $value
 * @param U $object
 *
 * @return U|null
 */
function template_bound_by_another_template(?object $value, object $object): ?object
{
    return $value;
}

/**
 * @template T of array-key
 * @template U of object
 *
 * @param T $key
 * @param U $object
 *
 * @return int|string|U
 */
function template_bound_array_key(int|string $key, object $object): int|string|object
{
    return $key;
}

/**
 * @template T of array-key|float
 * @template U of object
 *
 * @param T $key
 * @param U $object
 *
 * @return int|string|U
 */
function template_bound_too_wide(int|string|float $key, object $object): int|string|object
{
    // @mago-expect analysis:invalid-return-statement
    return $key;
}
