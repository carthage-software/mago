<?php

declare(strict_types=1);

/**
 * @param array<int|string, int> $values
 * @param list<int> $prefix
 */
function prepend(array $values, array $prefix): int
{
    array_unshift($values, ...$prefix);

    foreach ($values as $key => $_) {
        if (is_string($key)) {
            return 1;
        }
    }

    return $values['k'] ?? 0;
}

/**
 * @param array<int|string, int> $values
 * @param list<int> $suffix
 * @return array<int|string, int>
 */
function append(array $values, array $suffix): array
{
    array_push($values, ...$suffix);

    return $values;
}
