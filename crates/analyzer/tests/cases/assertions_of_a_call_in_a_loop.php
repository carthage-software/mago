<?php

declare(strict_types=1);

/**
 * @param array<int, int> $numbers
 * @param array<int, string> $names
 */
function first_name(array $numbers, array $names): string
{
    $items = $numbers;
    foreach ([1, 2] as $_) {
        if (array_is_list($items) && $items !== []) {
            if (is_string($items[0])) {
                return $items[0];
            }
        }

        $items = $names;
    }

    return 'none';
}

/**
 * @template T
 *
 * @param T $expected
 *
 * @assert-if-true T $value
 */
function has_type_of(mixed $expected, mixed $value): bool
{
    return get_debug_type($expected) === get_debug_type($value);
}

function find(int $number, mixed $value): string
{
    $expected = 'text';
    for ($i = 0; $i < 2; $i++) {
        if (has_type_of($expected, $value)) {
            return is_int($value) ? 'int' : 'string';
        }

        $expected = $number;
    }

    return 'none';
}

/**
 * @template T
 *
 * @param T $expected
 *
 * @assert-if-false T $value
 */
function has_other_type_than(mixed $expected, mixed $value): bool
{
    return get_debug_type($expected) !== get_debug_type($value);
}

function find_negated(int $number, mixed $value): string
{
    $expected = 'text';
    for ($i = 0; $i < 2; $i++) {
        if (has_other_type_than($expected, $value)) {
            $expected = $number;

            continue;
        }

        return is_int($value) ? 'int' : 'string';
    }

    return 'none';
}

function find_in_the_condition(int $number, mixed $value): int
{
    $expected = 'text';
    $i = 0;
    while (!has_type_of($expected, $value) || !is_int($value)) {
        if ($i++ > 2) {
            return 0;
        }

        $expected = $number;
    }

    return 1;
}

function find_in_the_step(int $number, mixed $value): string
{
    $found = 'none';
    $expected = 'text';
    $next = 'text';
    for ($i = 0; $i < 3; $found = has_type_of($expected, $value) && is_int($value) ? 'int' : $found, $i++) {
        $expected = $next;
        $next = $number;
    }

    return $found;
}
