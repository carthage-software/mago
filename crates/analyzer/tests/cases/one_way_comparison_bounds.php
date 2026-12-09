<?php

declare(strict_types=1);

/**
 * @return int<28, 31>
 */
function days_in(int $month): int
{
    return $month === 2 ? 28 : 31;
}

/**
 * @return int<0, 10>
 */
function limit(): int
{
    return 5;
}

/**
 * @return int<1, 31>
 *
 * @throws InvalidArgumentException
 */
function day(int $day, int $month): int
{
    if ($day < 1 || $day > 31 || $day > days_in($month)) {
        throw new InvalidArgumentException('Invalid day.');
    }

    return $day;
}

/**
 * @return int<29, max>
 */
function past_february(int $day): int
{
    if ($day > days_in(2)) {
        return $day;
    }

    return 29;
}

/**
 * @return int<min, 0>|int<2, max>
 */
function not_one(int $x, int $y): int
{
    if ($x > limit() && $y === 1) {
        return 0;
    }

    // @mago-expect analysis:invalid-return-statement
    return $y;
}

function pad(string $buffer, int $offset): string
{
    $length = strlen($buffer);
    if ($offset > $length) {
        return str_repeat("\0", $offset - $length);
    }

    return '';
}
