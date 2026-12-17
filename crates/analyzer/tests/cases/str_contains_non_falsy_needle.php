<?php

declare(strict_types=1);

/**
 * @return truthy-string|null
 */
function str_contains_literal_needle(string $haystack): null|string
{
    return str_contains($haystack, 'ab') ? $haystack : null;
}

/**
 * @param truthy-string $needle
 *
 * @return truthy-string|null
 */
function str_starts_with_truthy_needle(string $haystack, string $needle): null|string
{
    return str_starts_with($haystack, $needle) ? $haystack : null;
}

/**
 * @return truthy-string|null
 */
function str_contains_zero_needle(string $haystack): null|string
{
    // @mago-expect analysis:invalid-return-statement
    return str_contains($haystack, '0') ? $haystack : null;
}
