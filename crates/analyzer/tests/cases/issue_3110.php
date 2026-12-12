<?php

declare(strict_types=1);

/** @param array-key $key */
function issue_3110_with_array_key(string|bool $value, $key): string
{
    if ($key == $value) {
        return is_bool($value) ? 'bool' : 'string';
    }

    return 'none';
}

/** @param array-key $key */
function issue_3110_reversed(string|bool|float $value, $key): string
{
    if ($value == $key) {
        return is_bool($value) ? 'bool' : (is_float($value) ? 'float' : 'string');
    }

    return 'none';
}

/** @param array-key $key */
function issue_3110_identical(string|bool $value, $key): string
{
    if ($key === $value) {
        return $value;
    }

    return 'none';
}
