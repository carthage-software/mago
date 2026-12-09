<?php

declare(strict_types=1);

/**
 * @param array<string, int> $first
 * @param array<string, int> $second
 *
 * @return array<string, int>
 */
function unpacked_string_keys_into_builtin_variadic(array $first, array $second): array
{
    // @mago-expect analysis:invalid-named-argument
    return array_merge($first, ...['key' => $second]);
}

function unpacked_string_keys_into_user_variadic_collect(int ...$numbers): int
{
    return array_sum($numbers);
}

function unpacked_string_keys_into_user_variadic(): int
{
    return unpacked_string_keys_into_user_variadic_collect(...['foo' => 1]);
}
