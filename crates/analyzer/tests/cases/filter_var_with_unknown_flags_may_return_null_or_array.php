<?php

declare(strict_types=1);

/**
 * @return array<array-key, mixed>|int|null
 */
function filter_var_unknown_flags(string $value, int $flags): array|int|null
{
    $result = filter_var($value, FILTER_VALIDATE_INT, $flags);
    if ($result === null) {
        return null;
    }

    if ($result === false) {
        return 0;
    }

    return $result;
}

/**
 * @param array{flags?: int} $options
 */
function filter_var_optional_flags(string $value, array $options): ?int
{
    $result = filter_var($value, FILTER_VALIDATE_INT, $options);

    return is_int($result) ? $result : null;
}

function filter_var_known_flags(string $value): int|false
{
    return filter_var($value, FILTER_VALIDATE_INT);
}
