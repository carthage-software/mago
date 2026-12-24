<?php

declare(strict_types=1);

function takes(string $s, int $n, int ...$rest): void
{
}

/** @param list<string> $l */
function valid(array $l): void
{
    takes(...['x', 1]);
    takes(...['x', 1, 2, 3]);
    takes('x', ...[1, 2]);
    $upper = array_map(...['strtoupper', $l]);
}

function wrong_fixed_item(): void
{
    // @mago-expect analysis:invalid-argument
    takes(...['x', 'y']);
}

function wrong_variadic_item(): void
{
    // @mago-expect analysis:invalid-argument
    takes(...['x', 1, 'z']);
}
