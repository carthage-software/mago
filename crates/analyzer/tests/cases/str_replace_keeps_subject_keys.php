<?php

declare(strict_types=1);

/**
 * @param list<int> $ids
 *
 * @return array<int, string>
 */
function str_replace_of_int_list(array $ids): array
{
    return str_replace('1', '2', $ids);
}

/**
 * @param list<int> $ids
 *
 * @return array<int, string>|null
 */
function preg_replace_of_int_list(array $ids): ?array
{
    return preg_replace('/1/', '2', $ids);
}

/**
 * @param array<string, string> $names
 *
 * @return array<string, string>
 */
function str_ireplace_keeps_string_keys(array $names): array
{
    return str_ireplace('a', 'b', $names);
}

function str_replace_of_string(string $name): string
{
    return str_replace('a', 'b', $name);
}
