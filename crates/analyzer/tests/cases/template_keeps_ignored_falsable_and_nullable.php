<?php

declare(strict_types=1);

/**
 * @template T
 * @param T $value
 * @param T ...$values
 * @return T
 */
function pick_ignored_falsable(mixed $value, mixed ...$values): mixed
{
    return $value;
}

/** @ignore-falsable-return */
function maybe_false_string(): string|false
{
    return false;
}

/** @ignore-nullable-return */
function maybe_null_string(): ?string
{
    return null;
}

function takes_plain_string(string $value): void
{
    echo $value;
}

function use_ignored_flags_through_templates(): void
{
    takes_plain_string(maybe_false_string());
    takes_plain_string(pick_ignored_falsable(maybe_false_string()));
    takes_plain_string(pick_ignored_falsable(maybe_false_string(), maybe_false_string()));
    takes_plain_string(pick_ignored_falsable(maybe_null_string()));
}
