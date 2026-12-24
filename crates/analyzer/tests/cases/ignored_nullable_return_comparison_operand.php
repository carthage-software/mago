<?php

declare(strict_types=1);

/**
 * @return int|null
 *
 * @ignore-nullable-return
 */
function number(): ?int
{
    return 1;
}

function compare(): bool
{
    return number() < 2;
}

echo compare() ? 'yes' : 'no';
