<?php

declare(strict_types=1);

/** @param list<int>|null $numbers */
function first_or_null(?array $numbers): ?int
{
    if ([] === $numbers) {
        return 0;
    }

    \Mago\confirm($numbers, 'non-empty-list<int>|null');

    return $numbers === null ? null : $numbers[0];
}

/** @param list<int>|null $numbers */
function neither_null_nor_empty(?array $numbers): int
{
    if ($numbers !== [] && $numbers !== null) {
        return $numbers[0];
    }

    return 0;
}

/** @param list<int>|null $numbers */
function loosely_not_empty(?array $numbers): int
{
    // @mago-expect analysis:possibly-null-operand
    if ($numbers != []) {
        return $numbers[0];
    }

    return 0;
}

/** @param list<int>|null $numbers */
function not_empty(?array $numbers): int
{
    if (!empty($numbers)) {
        return $numbers[0];
    }

    return 0;
}
