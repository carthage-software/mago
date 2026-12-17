<?php

declare(strict_types=1);

/**
 * @template T of array{int, string}
 *
 * @param T $pair
 */
function destructure_template_pair(array $pair): string
{
    [$number, $text] = $pair;

    return $text . $number;
}

/**
 * @template T of int
 *
 * @param T $number
 */
function destructure_template_int(int $number): void
{
    // @mago-expect analysis:invalid-destructuring-source,mixed-assignment
    [$first] = $number;
}
