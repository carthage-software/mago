<?php

declare(strict_types=1);

/**
 * @return non-empty-list<string>|null
 *
 * @ignore-nullable-return
 */
function ignore_nullable_offset_maybe(): ?array
{
    return rand(0, 1) ? ['a'] : null;
}

function ignore_nullable_offset_from_function(): string
{
    $x = ignore_nullable_offset_maybe();

    return $x[0] ?? 'default';
}

function ignore_nullable_offset_from_argv(): string
{
    global $argv;

    return $argv[0] ?? 'default';
}

function ignore_nullable_offset_isset(): string
{
    $x = ignore_nullable_offset_maybe();
    if (isset($x[0])) {
        return $x[0];
    }

    return '';
}
