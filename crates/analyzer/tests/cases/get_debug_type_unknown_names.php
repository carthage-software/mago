<?php

declare(strict_types=1);

final class Known {}

function never_object(mixed $value): bool
{
    // @mago-expect analysis:redundant-comparison
    return get_debug_type($value) === 'object';
}

function never_upper_int(mixed $value): bool
{
    // @mago-expect analysis:redundant-comparison
    return 'INT' === get_debug_type($value);
}

function never_number(mixed $value): bool
{
    // @mago-expect analysis:redundant-comparison
    return get_debug_type($value) !== '1';
}

function never_leading_separator(mixed $value): bool
{
    // @mago-expect analysis:redundant-comparison
    return get_debug_type($value) === '\Known';
}

function names_it_returns(mixed $value): int
{
    return match (true) {
        get_debug_type($value) === 'int' => 1,
        get_debug_type($value) === 'null' => 2,
        get_debug_type($value) === 'Known' => 3,
        get_debug_type($value) === 'resource (stream)' => 4,
        get_debug_type($value) === 'class@anonymous' => 5,
        get_debug_type($value) === 'Known@anonymous' => 6,
        get_debug_type($value) === 'App\Model' => 7,
        default => 0,
    };
}
