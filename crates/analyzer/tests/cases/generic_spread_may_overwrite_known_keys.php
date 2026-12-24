<?php

declare(strict_types=1);

/**
 * @template K of string
 *
 * @param array<K, string> $overrides
 */
function mode(array $overrides): string
{
    $options = ['mode' => 'default', ...$overrides];

    return $options['mode'] === 'default' ? 'default' : 'custom';
}

/**
 * @param array<'a'|'b', int> $values
 *
 * @return array{'a': int|'x', 'c': 'y', ...<'a'|'b', int>}
 */
function only_listed_keys(array $values): array
{
    return ['a' => 'x', 'c' => 'y', ...$values];
}
