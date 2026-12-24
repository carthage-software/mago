<?php

declare(strict_types=1);

/**
 * @return list<int>|null
 *
 * @ignore-nullable-return
 */
function pair(): ?array
{
    return [1, 2];
}

function sum(): int
{
    [$a, $b] = pair();

    return $a + $b;
}

echo sum();
