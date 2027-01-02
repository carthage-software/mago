<?php

declare(strict_types=1);

/** @param list<int> $numbers */
function reduce_without_first_value(array $numbers, ?int $start): int
{
    $last = array_reduce($numbers, static fn($carry, $number): int => $number);
    \Mago\confirm($last, 'int|null');
    \Mago\confirm(array_reduce($numbers, static fn(?int $carry, int $number): int => ($carry ?? 0) + $number, $start), 'int|null');
    \Mago\confirm(array_reduce($numbers, static fn(int $carry, int $number): int => $carry + $number, 0), 'int');
    \Mago\confirm(array_reduce([1, 2], static fn(?int $carry, int $number): int => ($carry ?? 0) + $number), 'int');
    if ($last === null) {
        return 0;
    }

    return $last;
}
