<?php

declare(strict_types=1);

final class Pair
{
    public function __invoke(int $a, int $b): int
    {
        return $a + $b;
    }
}

function pair(int $a, int $b): int
{
    return $a + $b;
}

/** @param list<int> $numbers */
function one_array(array $numbers): void
{
    // @mago-expect analysis:possibly-invalid-argument
    array_map(new Pair(), $numbers);
    // @mago-expect analysis:invalid-argument
    array_map(fn(int $a, int $b): int => $a + $b, $numbers);
    // @mago-expect analysis:possibly-invalid-argument
    array_map('pair', $numbers);

    array_map(fn(int $a, ?int $b = null): int => $a + ($b ?? 0), $numbers);
    array_map(fn(int ...$values): int => array_sum($values), $numbers);
}

/** @param list<string> $strings */
function two_arrays(array $strings): void
{
    // @mago-expect analysis:possibly-invalid-argument
    array_map('strtoupper', $strings, $strings);

    array_map(fn(string $a, string $b): string => $a . $b, $strings, $strings);
    array_map(static fn(string $a): string => $a, $strings, $strings);
}
