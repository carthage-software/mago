<?php

declare(strict_types=1);

/**
 * @template TFirst of int|string
 * @template TSecond of string|bool
 *
 * @param TFirst $first
 * @param TSecond $second
 */
function loose_equality_between_templates_keeps_their_bounds(mixed $first, mixed $second): bool
{
    if ($first == $second) {
        return is_int($first);
    }

    return false;
}

/**
 * @template TFirst of int|string
 * @template TSecond of string|bool
 *
 * @param TFirst $first
 * @param TSecond $second
 */
function identity_between_templates_narrows_to_their_overlap(mixed $first, mixed $second): bool
{
    if ($first === $second) {
        return is_string($first); // @mago-expect analysis:redundant-condition-given-docblock-type
    }

    return false;
}
