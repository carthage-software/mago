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

function add(int ...$values): int
{
    return array_sum($values);
}

function total(): int
{
    return add(...numbers());
}

function total_null(): int
{
    return add(...nothing());
}

echo total();
