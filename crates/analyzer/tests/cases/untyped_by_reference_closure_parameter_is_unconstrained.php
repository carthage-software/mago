<?php

declare(strict_types=1);

/**
 * @param array<string, int> $array
 *
 * @return array<string, mixed>
 */
function label(array $array): array
{
    array_walk($array, function (&$value, $key): void {
        $value = $key . ':' . (string) $value;
    });

    return $array;
}

/**
 * @param array<string, int> $array
 */
function typed(array $array): void
{
    array_walk($array, function (int &$value): void {
        // @mago-expect analysis:reference-constraint-violation
        $value = 'x';
    });
}
