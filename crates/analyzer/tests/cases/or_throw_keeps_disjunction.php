<?php

declare(strict_types=1);

/**
 * @throws RuntimeException
 */
function or_throw_keeps_disjunction(?string $a, ?string $b): int
{
    $a !== null || $b !== null || throw new RuntimeException();

    return strlen($a ?? $b);
}

/**
 * @throws RuntimeException
 */
function and_throw_keeps_disjunction(?string $a, ?string $b): int
{
    $a === null && $b === null && throw new RuntimeException();

    return $a === null ? strlen($b) : 1;
}
