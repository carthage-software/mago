<?php

declare(strict_types=1);

function take_object(object $value): void
{
    echo $value::class;
}

/** @param callable(int): string|array<int> $callback */
function array_then_string(callable|array $callback): void
{
    if (!is_array($callback) && !is_string($callback)) {
        take_object($callback);
    }
}

/** @param callable(int): string|array<int> $callback */
function string_then_array(callable|array $callback): void
{
    if (!is_string($callback) && !is_array($callback)) {
        take_object($callback);
    }
}

/** @param callable(int): string $callback */
function nested(callable $callback): void
{
    if (!is_array($callback)) {
        if (!is_string($callback)) {
            take_object($callback);
        }
    }
}
