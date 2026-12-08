<?php

declare(strict_types=1);

/** @param non-empty-array<string, int> $values */
function consume(array $values): void
{
    echo count($values);
}

/** @param non-empty-array{k0?: int, k1?: int} $shape */
function via_ternary(array $shape): void
{
    $maybe = rand(0, 1) ? $shape : null;
    if ($maybe !== null) {
        consume($maybe);
    }
}

/** @param array{k0?: int, k1?: int} $shape */
function via_if(array $shape): void
{
    $maybe = null;
    if ($shape) {
        $maybe = $shape;
    }

    if ($maybe !== null) {
        consume($maybe);
    }
}
