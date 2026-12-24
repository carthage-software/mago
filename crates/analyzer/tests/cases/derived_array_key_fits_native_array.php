<?php

declare(strict_types=1);

/**
 * @template T of array
 * @template K of array-key
 *
 * @param T $rows
 * @param K $column
 *
 * @return array<value-of<T[K]>, int>
 */
function derived_array_key_fits_native_array(array $rows, string|int $column): array
{
    return [];
}
