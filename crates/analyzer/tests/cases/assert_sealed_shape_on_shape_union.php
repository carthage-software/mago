<?php

declare(strict_types=1);

/** @psalm-assert-if-true array{b?: string} $value */
function is_b_shape(mixed $value): bool
{
    return is_array($value) && array_diff_key($value, ['b' => true]) === [];
}

/** @param array{a: int, c: bool}|array{b: string, d: int}|array{} $value */
function empty_array_survives(array $value): int
{
    if (is_b_shape($value)) {
        if ($value === []) {
            return 1;
        }

        return 2;
    }

    return 3;
}

/** @psalm-assert-if-true array{b: string} $value */
function has_b(mixed $value): bool
{
    return is_array($value) && isset($value['b']) && is_string($value['b']);
}

/**
 * @param array{b: string, d?: int}|array{a: int} $value
 *
 * @return array{b: string}
 */
function required_key_stays_required(array $value): array
{
    if (has_b($value)) {
        return $value;
    }

    return ['b' => ''];
}
