<?php

declare(strict_types=1);

/**
 * @param list<int> $values
 * @return list<int>|array<array-key, string>
 */
function label(array $values, string $key): array
{
    $values[$key] = 'x';

    // @mago-expect analysis:invalid-return-statement
    return $values;
}

/**
 * @param list<int> $values
 * @return non-empty-array<array-key, int|string>
 */
function labelled(array $values, string $key): array
{
    $values[$key] = 'x';

    return $values;
}
