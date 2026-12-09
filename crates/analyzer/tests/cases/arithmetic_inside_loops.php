<?php

declare(strict_types=1);

/**
 * @param list<int> $xs
 *
 * @return list<int<0, 255>>
 */
function bytes(array $xs): array
{
    $out = [];
    foreach ($xs as $x) {
        $out[] = $x & 0xFF;
    }

    return $out;
}

/**
 * @param list<int> $xs
 *
 * @return int<0, 65520>
 */
function checksum(array $xs): int
{
    $sum = 0;
    foreach ($xs as $x) {
        $sum = ($sum + ($x & 0xFF)) % 65521;
    }

    return $sum;
}

/**
 * @param list<int> $xs
 *
 * @return list<float>
 */
function inverses(array $xs): array
{
    $out = [];
    foreach ($xs as $x) {
        $out[] = $x ** -1;
    }

    return $out;
}

/**
 * @param list<int> $xs
 */
function ratios(array $xs): void
{
    foreach ($xs as $x) {
        // @mago-expect analysis:invalid-operand,no-value
        echo $x / 0;
    }
}
