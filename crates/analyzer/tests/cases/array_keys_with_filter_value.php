<?php

declare(strict_types=1);

/**
 * @param non-empty-array<string, int|null> $stock
 *
 * @return non-empty-list<string>
 */
function array_keys_without_filter_value(array $stock): array
{
    return array_keys($stock);
}

/**
 * @param non-empty-array<string, int|null> $stock
 *
 * @return list<string>
 */
function array_keys_with_null_filter_value(array $stock): array
{
    $keys = array_keys($stock, null);
    if ([] === $keys) {
        return [];
    }

    return $keys;
}
