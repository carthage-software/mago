<?php

declare(strict_types=1);

/** @param array{a: string}|array{b: string} $value */
function takes(array $value): void
{
    echo count($value);
}

/** @param array{a: int}|array{b: int} $shape */
function stringify(array $shape): void
{
    takes(array_map(static fn(int $number): string => (string) $number, $shape));
}

/**
 * @param array{a: int, b: int}|array{} $shape
 *
 * @return array{a: int, b: int}|array{}
 */
function doubled(array $shape): array
{
    return array_map(static fn(int $number): int => $number * 2, $shape);
}
