<?php

declare(strict_types=1);

/**
 * @ignore-nullable-return
 */
function clean_or_null(string $value): ?string
{
    return $value === '' ? null : $value;
}

/**
 * @ignore-falsable-return
 */
function clean_or_false(string $value): string|false
{
    return $value === '' ? false : $value;
}

function strict_or_null(string $value): ?string
{
    return $value === '' ? null : $value;
}

/**
 * @param callable(string): string $callback
 */
function apply_to_a(callable $callback): string
{
    return $callback('a');
}

apply_to_a(static fn(string $value) => clean_or_null($value));
apply_to_a(static fn(string $value) => clean_or_false($value));
apply_to_a('clean_or_null');
apply_to_a('clean_or_false');
apply_to_a(clean_or_null(...));
apply_to_a(clean_or_false(...));

// @mago-expect analysis:invalid-argument
apply_to_a(strict_or_null(...));
