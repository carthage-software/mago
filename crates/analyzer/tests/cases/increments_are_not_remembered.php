<?php

declare(strict_types=1);

/**
 * @param array<int, int> $values
 */
function increments_are_not_remembered_in_index(array $values, int $index): bool
{
    if ($values[$index++] === 5) {
        return $values[$index++] === 5;
    }

    return false;
}

function increments_are_not_remembered_after_break(bool $stop): bool
{
    $slot = 0;
    while (++$slot < 5) {
        if ($stop) {
            break;
        }
    }

    return $slot === 5;
}
