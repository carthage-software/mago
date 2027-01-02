<?php

declare(strict_types=1);

namespace NumericStringKeysInTheRestOfAShape;

/** @param array{a: string, ...<numeric-string, int>} $values */
function has_int_key(array $values): bool
{
    foreach ($values as $key => $_) {
        if (is_int($key)) {
            return true;
        }
    }

    return false;
}

/** @param array{0: string, ...<decimal-int-string, int>} $values */
function read(array $values, int $index): void
{
    \Mago\confirm($values[$index] ?? null, 'int|null|string');
}
