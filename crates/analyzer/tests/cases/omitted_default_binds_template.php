<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param array<string, T> $a
 * @param T $b
 *
 * @return T
 */
function omitted_default_binds_template_get(array $a, string $k, mixed $b = false): mixed
{
    return $a[$k] ?? $b;
}

/**
 * @template T
 *
 * @param list<T> $a
 * @param T $b
 *
 * @return (T is int ? 'int' : 'other')
 */
function omitted_default_binds_template_kind(array $a, mixed $b = false): string
{
    return is_int($a[0] ?? $b) ? 'int' : 'other';
}

/**
 * @param array<string, int> $map
 * @param list<int> $list
 */
function omitted_default_binds_template(array $map, array $list): int
{
    $value = omitted_default_binds_template_get($map, 'a');
    if ($value === false || omitted_default_binds_template_kind($list) === 'other') {
        return 0;
    }

    return $value;
}

/**
 * @param array<string, int> $map
 */
function omitted_default_binds_template_given(array $map): int
{
    return omitted_default_binds_template_get($map, 'a', 0);
}
