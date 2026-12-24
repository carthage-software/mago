<?php

declare(strict_types=1);

/**
 * @param array<string, string> $a
 */
function check_offset(array $a, string $k): int
{
    if (is_string($a[$k] ?? null)) {
        return 1;
    } else {
        return 2;
    }
}

/**
 * @param array<string, int|string> $a
 */
function int_or_unset(array $a, string $k): ?int
{
    if (is_string($a[$k] ?? null)) {
        return null;
    }

    return $a[$k] ?? null;
}

/**
 * @param list<int> $values
 *
 * @return array<string, 'a'>
 */
function collect_attributes(array $values, string $key): array
{
    $attributes = [];
    foreach ($values as $_) {
        if (is_string($attributes[$key] ?? null)) {
            continue;
        }

        $attributes[$key] = 'a';
    }

    return $attributes;
}
