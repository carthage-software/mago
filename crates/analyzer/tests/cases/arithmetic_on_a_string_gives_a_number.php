<?php

declare(strict_types=1);

/** @param array<string, string> $query */
function offset_of(array $query): int
{
    $page = $query['page'] ?? 1;

    // @mago-expect analysis:possibly-invalid-operand,invalid-return-statement
    return ($page - 1) * 20;
}

function sum(string $a, string $b): int|float
{
    return $a + $b; // @mago-expect analysis:invalid-operand(2)
}

function scale(string $a): float
{
    return $a * 1.5; // @mago-expect analysis:invalid-operand
}

function mask(string $a): int
{
    return 8 | $a; // @mago-expect analysis:invalid-operand
}

/** @param array-key $key */
function next_key(int|string $key): int
{
    return $key + 1; // @mago-expect analysis:possibly-invalid-operand
}

function mask_either(int|string $a, string $b): int|string
{
    return $a | $b; // @mago-expect analysis:possibly-invalid-operand
}
