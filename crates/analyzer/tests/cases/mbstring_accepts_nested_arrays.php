<?php

declare(strict_types=1);

/**
 * @param array<string, string|array<string, string>> $nested
 */
function mbstring_accepts_nested_arrays(array $nested): bool
{
    $converted = mb_convert_encoding($nested, 'UTF-8');

    return false !== $converted && mb_check_encoding($nested);
}
