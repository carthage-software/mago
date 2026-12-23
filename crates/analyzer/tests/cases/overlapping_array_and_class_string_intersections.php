<?php

declare(strict_types=1);

/**
 * @param array<array-key, int>&array<int, scalar> $values
 *
 * @return array<int, int>
 */
function overlapping_array_intersection(array $values): array
{
    return $values;
}

/**
 * @param non-empty-array<array-key, int>&array<int, scalar> $values
 *
 * @return non-empty-array<int, int>
 */
function overlapping_non_empty_array_intersection(array $values): array
{
    return $values;
}

/**
 * @param class-string&literal-string $class
 *
 * @return class-string
 */
function class_string_and_literal_string(string $class): string
{
    return $class;
}

/**
 * @param literal-string&class-string<Countable> $class
 *
 * @return class-string<Countable>
 */
function literal_string_and_class_string(string $class): string
{
    return $class;
}
