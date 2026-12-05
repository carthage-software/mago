<?php

declare(strict_types=1);

final class Box
{
    public null|int $n = null;

    /** @var array<string, list<int>> */
    public array $items = [];
}

function property(?Box $box): int
{
    if (($box?->n ?? null) !== null) {
        return $box->n;
    }

    return 0;
}

function offset(?Box $box): int
{
    if (($box?->items['k'] ?? null) !== null) {
        return count($box->items['k']);
    }

    return 0;
}

function early_return(?Box $box): int
{
    if (($box?->n ?? null) === null) {
        return 0;
    }

    return $box->n;
}

function null_branch_keeps_the_receiver_nullable(?Box $box): Box
{
    if (null === ($box?->n ?? null)) {
        // @mago-expect analysis:nullable-return-statement
        // @mago-expect analysis:invalid-return-statement
        return $box;
    }

    return $box;
}
