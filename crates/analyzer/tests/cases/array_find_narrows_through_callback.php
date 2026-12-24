<?php

declare(strict_types=1);

/**
 * @param list<mixed> $rows
 *
 * @return array<array-key, mixed>
 */
function find_first_array(array $rows): array
{
    return array_find($rows, static fn(mixed $row): bool => is_array($row)) ?? [];
}

/**
 * @param list<int|string> $values
 */
function find_first_int(array $values): ?int
{
    return array_find($values, static fn(int|string $value): bool => is_int($value));
}
