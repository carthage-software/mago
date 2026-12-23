<?php

declare(strict_types=1);

/**
 * @template T of array{a: int, b: string}|null
 * @template K of 'a'|'b'
 *
 * @param T $row
 * @param K $key
 *
 * @return T[K]
 */
function index_access_of_nullable_template(?array $row, string $key): mixed
{
    return $row[$key] ?? null;
}

/**
 * @return array{a: int, b: string}|null
 */
function index_access_of_nullable_template_row(): ?array
{
    return null;
}

function index_access_of_nullable_template_keeps_null(): string
{
    $value = index_access_of_nullable_template(index_access_of_nullable_template_row(), 'b');
    if ($value === null) {
        return 'none';
    }

    return $value;
}
