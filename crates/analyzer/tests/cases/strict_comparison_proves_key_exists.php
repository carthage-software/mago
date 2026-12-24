<?php

declare(strict_types=1);

/**
 * @param array{int, int, int} $values
 */
function strict_comparison_proves_key_exists_takes(array $values): void
{
    echo $values[0];
}

/**
 * @param array{int, int, int} $values
 */
function strict_comparison_proves_key_exists(array $values, int $index): void
{
    if ($values[$index] === 0) {
        $values[$index] = 5;
        strict_comparison_proves_key_exists_takes($values);
    }
}

/**
 * @param array<string, mixed> $attributes
 */
function strict_comparison_proves_key_exists_after_isset(array $attributes, string $element, string $name): bool
{
    // @mago-expect analysis:mixed-assignment
    $allowed = $attributes[$element] ?? null;
    if (!is_array($allowed)) {
        return false;
    }

    if (!isset($allowed[$name]) || '' === $allowed[$name]) {
        return false;
    }

    return is_array($allowed[$name]);
}

/**
 * @param array<array-key, mixed> $outer
 */
function strict_comparison_proves_key_exists_mixed_base(array $outer, string $element, string $name): int
{
    // @mago-expect analysis:mixed-assignment
    $allowed = $outer[$element];
    if (!isset($allowed[$name]) || '' === $allowed[$name]) {
        return 0;
    }

    return count($allowed);
}
