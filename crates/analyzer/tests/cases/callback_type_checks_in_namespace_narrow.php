<?php

declare(strict_types=1);

namespace CallbackTypeChecks;

/**
 * @param list<int|string> $values
 *
 * @return array<int, int>
 */
function callback_ints(array $values): array
{
    return array_filter($values, static fn(int|string $value): bool => is_int($value));
}

/**
 * @param list<mixed> $rows
 *
 * @return array<int, array<array-key, mixed>>
 */
function callback_arrays(array $rows): array
{
    return array_filter($rows, static fn(mixed $row): bool => is_array($row));
}
