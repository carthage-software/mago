<?php

declare(strict_types=1);

/**
 * @param array<array-key, string> $arg
 * @return array<int, string>
 */
function filter_key_closure(array $arg): array
{
    return array_filter($arg, fn(int|string $k): bool => is_int($k), ARRAY_FILTER_USE_KEY);
}

/**
 * @param array<array-key, int> $arg
 * @return array<string, int>
 */
function filter_key_named(array $arg): array
{
    return array_filter($arg, 'is_string', ARRAY_FILTER_USE_KEY);
}

/**
 * @return array{1?: 2}
 */
function filter_key_shape(): array
{
    return array_filter([1 => 2, 'three' => 'four'], 'is_int', ARRAY_FILTER_USE_KEY);
}

/**
 * @assert-if-true int $value
 * @assert-if-true string $key
 */
function filter_both_check(mixed $value, mixed $key): bool
{
    return is_int($value) && is_string($key);
}

/**
 * @param array<array-key, int|string> $arg
 * @return array<string, int>
 */
function filter_both(array $arg): array
{
    return array_filter($arg, 'filter_both_check', ARRAY_FILTER_USE_BOTH);
}

/**
 * @return array{'x'?: 3}
 */
function filter_both_shape(): array
{
    return array_filter([1 => 2, 'x' => 3, 'y' => 'z'], 'filter_both_check', ARRAY_FILTER_USE_BOTH);
}

/**
 * @return array{'a'?: 1}
 */
function filter_value_shape(): array
{
    return array_filter(['a' => 1, 'b' => 'x'], 'is_int');
}
