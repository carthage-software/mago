<?php

declare(strict_types=1);

/**
 * @param list<int> $numbers
 * @param list<string> $strings
 */
function same_numbers(array $numbers, array $strings): int
{
    if ($numbers == $strings) {
        return $numbers[0] ?? 0;
    }

    return 0;
}

/** @param list<int> $numbers */
function one_as_string(array $numbers): int
{
    if ($numbers == ['1']) {
        return count($numbers);
    }

    return 0;
}
