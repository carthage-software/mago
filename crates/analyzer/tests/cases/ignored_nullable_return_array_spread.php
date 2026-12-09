<?php

declare(strict_types=1);

/**
 * @return list<int>|null
 *
 * @ignore-nullable-return
 */
function numbers(): ?array
{
    return [1, 2];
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

/**
 * @return list<int>
 */
function copy_numbers(): array
{
    return [...numbers()];
}

/**
 * @return array<mixed>
 */
function copy_null(): array
{
    return [...nothing()];
}

echo count(copy_numbers());
