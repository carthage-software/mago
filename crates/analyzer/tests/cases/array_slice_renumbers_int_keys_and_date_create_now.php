<?php

declare(strict_types=1);

/**
 * @param array<int, string> $values
 *
 * @return list<string>
 */
function slice_renumbers_int_keys(array $values): array
{
    return array_slice($values, 1);
}

/**
 * @param array<string, int> $values
 *
 * @return array<string, int>
 */
function slice_keeps_string_keys(array $values): array
{
    return array_slice($values, 1);
}

/**
 * @param list<int> $values
 *
 * @return array<int, int>
 */
function slice_preserves_keys(array $values): array
{
    return array_slice($values, 1, null, true);
}

function date_create_now_year(): string
{
    return date_create()->format('Y');
}

function date_create_immutable_now(): DateTimeImmutable
{
    return date_create_immutable();
}
