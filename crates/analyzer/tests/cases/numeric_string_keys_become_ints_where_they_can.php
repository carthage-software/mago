<?php

declare(strict_types=1);

/**
 * @param list<numeric-string> $numerics
 * @param list<array{id: numeric-string, name: string}> $rows
 * @param array<numeric-string, int> $documented
 */
function numeric_keys(array $numerics, array $rows, array $documented): void
{
    \Mago\confirm(array_flip($numerics), 'array<int|numeric-string, non-negative-int>');
    \Mago\confirm(array_combine($numerics, $numerics), 'array<int|numeric-string, numeric-string>');
    \Mago\confirm(array_fill_keys($numerics, true), 'array<int|numeric-string, true>');
    \Mago\confirm(array_count_values($numerics), 'array<int|numeric-string, int>');
    \Mago\confirm(array_column($rows, 'name', 'id'), 'array<int|numeric-string, string>');
    \Mago\confirm($documented, 'array<int|numeric-string, int>');
}

/**
 * @param array<numeric-string, int> $documented
 *
 * @mago-expect analysis:possibly-invalid-argument
 */
function read_numeric_keys(array $documented): int
{
    $length = 0;
    foreach ($documented as $key => $count) {
        $length += strlen($key) + $count;
    }

    return $length;
}

/** @return array<numeric-string, string> */
function give_numeric_keys(): array
{
    return ['12' => 'twelve', '1.5' => 'one and a half'];
}
