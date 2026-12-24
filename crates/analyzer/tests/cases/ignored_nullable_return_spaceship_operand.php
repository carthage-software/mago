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

function compare(): int
{
    return number() <=> 1;
}

echo compare();
