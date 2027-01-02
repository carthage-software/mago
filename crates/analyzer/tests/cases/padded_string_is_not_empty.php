<?php

declare(strict_types=1);

/** @return non-falsy-string */
function pad_to_five(string $text): string
{
    return str_pad($text, 5);
}

/** @return non-empty-string */
function pad_to_one(string $text): string
{
    return str_pad($text, 1);
}

/**
 * @param non-falsy-string $name
 *
 * @return non-falsy-string
 */
function pad_a_name(string $name, int $length): string
{
    return str_pad($name, $length);
}

/** @return non-empty-string */
function pad_to_any_length(string $text, int $length): string
{
    // @mago-expect analysis:invalid-return-statement
    return str_pad($text, $length);
}
