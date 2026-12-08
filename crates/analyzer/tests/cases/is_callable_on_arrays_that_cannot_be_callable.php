<?php

declare(strict_types=1);

/** @param array<string, string> $headers */
function string_keys(array $headers): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if (is_callable($headers)) {
        echo 1;
    }
}

/** @param list{int, int} $pair */
function int_items(array $pair): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if (is_callable($pair)) {
        echo 1;
    }
}

/** @param array{name: string, method: string} $named */
function named_keys(array $named): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if (is_callable($named)) {
        echo 1;
    }
}

/** @param list{string, string, string} $triple */
function three_items(array $triple): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if (is_callable($triple)) {
        echo 1;
    }
}

/** @param array<string, string> $headers */
function compared(array $headers, callable $callback): bool
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    return $headers === $callback;
}

/**
 * @param array<int, string> $parts
 * @param list<mixed> $items
 * @param list{object, string} $method
 * @param array{0: string, 1: string, 2?: int} $loose
 */
function may_be_callable(array $parts, array $items, array $method, array $loose): int
{
    return (is_callable($parts) ? 1 : 0)
        + (is_callable($items) ? 1 : 0)
        + (is_callable($method) ? 1 : 0)
        + (is_callable($loose) ? 1 : 0);
}
