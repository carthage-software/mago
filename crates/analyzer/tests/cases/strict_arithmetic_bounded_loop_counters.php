<?php

declare(strict_types=1);

function takes_int(int $x): void
{
}

/**
 * @param list<string> $items
 */
function walk(array $items, string $s): void
{
    $count = count($items);
    for ($i = 0; $i < $count; $i++) {
        takes_int($i);
        echo $items[$i];
    }

    for ($j = 0; $j < strlen($s); $j++) {
        echo $s[$j];
    }
}

function count_up(int $n): int
{
    $i = 0;
    while ($i < $n) {
        $i++;
    }

    return $i;
}

function count_down(int $n): int
{
    $i = 0;
    while ($n > $i) {
        $i++;
    }

    return $i;
}

function step_back(int $i, int $n): int
{
    if ($i > $n) {
        return $i - 1;
    }

    return $i;
}

/**
 * @return finite-float|nan-float|negative-infinite-float
 */
function below_five(float $f): float
{
    if ($f < 5) {
        return $f;
    }

    return 0.0;
}

/**
 * @return finite-float|nan-float|positive-infinite-float
 */
function not_below_five(float $f): float
{
    if ($f < 5) {
        return 5.0;
    }

    return $f;
}

function below_int(float|int $x, int $n): int|float
{
    if ($x < $n) {
        return $x;
    }

    return 0;
}

function unbounded(int $i): int
{
    // @mago-expect analysis:invalid-return-statement
    return $i + 1;
}

/**
 * @return finite-float|int<128, 159>
 */
function in_range(float|int $code): float|int
{
    if (128 <= $code && $code <= 159) {
        return $code;
    }

    return 128;
}

function guarded_increment(int $i): int
{
    if ($i < PHP_INT_MAX) {
        return $i + 1;
    }

    return $i;
}

function guarded_negation(int $i): int
{
    if ($i > PHP_INT_MIN) {
        return -$i;
    }

    return 0;
}

function scan(string $s, bool $ok): int
{
    $j = 0;
    while ($j < strlen($s) && $ok) {
        $j++;
    }

    if ($ok) {
        return $j;
    }

    return 0;
}
