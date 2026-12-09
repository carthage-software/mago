<?php

declare(strict_types=1);

function decrement_offset(string $value): void
{
    // @mago-expect analysis:invalid-array-access
    $value[2]--;
}

function increment_offset(string $value): void
{
    // @mago-expect analysis:invalid-array-access
    ++$value[0];
}

function append_to_offset(string $value): void
{
    // @mago-expect analysis:invalid-array-access
    $value[2] .= 'x';
}

/** @param string|list{int} $value */
function maybe_string(string|array $value): void
{
    // @mago-expect analysis:possibly-invalid-array-access
    $value[0]++;
}

function allowed_writes(string $value): string
{
    $value[0] = 'y';
    $value[1] ??= 'z';

    return $value;
}

/** @param list{int, int} $values */
function array_offset(array $values): void
{
    $values[0]++;
    $values[1] += 2;
}
