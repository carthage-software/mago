<?php

declare(strict_types=1);

/**
 * @param list<string> $lines
 */
function next_index(array $lines): int
{
    return count($lines) + 1;
}

/**
 * @param list<string> $a
 * @param list<string> $b
 */
function pairs(array $a, array $b): int
{
    return count($a) * count($b);
}

function underline(string $title): string
{
    return str_repeat('=', strlen($title) + 2);
}

function width(string $title): int
{
    return mb_strlen($title) + 1;
}

function after_colon(string $s): string
{
    $p = strpos($s, ':');

    return $p === false ? $s : substr($s, $p + 1);
}

/**
 * @return int<1, 2147483648>
 */
function roll(): int
{
    return mt_rand() + 1;
}

/**
 * @throws DivisionByZeroError
 * @throws ArithmeticError
 */
function half(int $i): int
{
    return intdiv($i, 2) + 1;
}

/**
 * @param int<0, 100> $i
 *
 * @return int<0, 33>
 *
 * @throws DivisionByZeroError
 * @throws ArithmeticError
 */
function third(int $i): int
{
    return intdiv($i, 3);
}

/**
 * @throws DivisionByZeroError
 * @throws ArithmeticError
 */
function negated(int $i): int
{
    // @mago-expect analysis:invalid-return-statement
    return intdiv($i, -1) + 1;
}

/**
 * @param Countable $items
 */
function countable(Countable $items): int
{
    // @mago-expect analysis:invalid-return-statement
    return count($items) + 1;
}
