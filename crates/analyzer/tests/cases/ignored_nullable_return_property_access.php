<?php

declare(strict_types=1);

final class Box
{
    public int $n = 1;
}

/**
 * @return Box|null
 *
 * @ignore-nullable-return
 */
function box(): ?Box
{
    return new Box();
}

/**
 * @return null
 *
 * @ignore-nullable-return
 */
function nothing()
{
    return null;
}

function read(): int
{
    return box()->n;
}

function write(): void
{
    box()->n = 2;
}

function check(): string
{
    return isset(box()->n) ? 'set' : 'unset';
}

function nullsafe(): string
{
    return box()?->n === null ? 'null' : 'set';
}

function read_null(): mixed
{
    return nothing()->n;
}

echo read(), check(), nullsafe();
write();
