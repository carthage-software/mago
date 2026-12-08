<?php

declare(strict_types=1);

/**
 * @template T of int
 *
 * @param T $value
 */
function equal_text(mixed $value, string $text): string
{
    if ($text != $value) {
        return 'different';
    } else {
        return $text;
    }
}

/**
 * @template T of string
 *
 * @param T $value
 */
function equal_number(mixed $value, int $number): int
{
    if ($number == $value) {
        return $number;
    }

    return 0;
}
