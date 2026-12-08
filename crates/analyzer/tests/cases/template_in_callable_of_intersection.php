<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param Countable&callable(): T $callback
 *
 * @return T
 */
function call_countable(Countable $callback): mixed
{
    return $callback();
}

/** @param Countable&callable(): string $callback */
function caller(Countable $callback): string
{
    return call_countable($callback);
}
