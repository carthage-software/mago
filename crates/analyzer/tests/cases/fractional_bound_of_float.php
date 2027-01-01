<?php

declare(strict_types=1);

function fractional_bound_step(float $rest): int
{
    if ($rest < 0.25) {
        return 1;
    } elseif ($rest < 0.5) {
        return 2;
    }

    return 3;
}

function fractional_bound_step_down(float $rest): int
{
    if ($rest > 0.5) {
        return 1;
    } elseif ($rest > 0.25) {
        return 2;
    }

    return 3;
}

function fractional_bound_or_equal(float $rest): int
{
    if ($rest <= 0.25) {
        return 1;
    } elseif (0.5 >= $rest) {
        return 2;
    } elseif ($rest < 1) {
        return 3;
    } elseif (1.25 > $rest) {
        return 4;
    }

    return 5;
}

function fractional_bound_between(float $rest): int
{
    if ($rest >= 0.25 && $rest < 0.5) {
        return 1;
    }

    if ($rest < 0.25 || $rest < 0.75) {
        return 2;
    }

    return 3;
}

function fractional_bound_int_or_float(int|float $rest): int
{
    if ($rest < 0.25) {
        return 1;
    } elseif ($rest < 0.5) {
        return 2;
    }

    return 3;
}

/**
 * @param numeric-string $rest
 */
function fractional_bound_numeric_string(string $rest): int
{
    if ($rest < 0.25) {
        return 1;
    } elseif ($rest < 0.5) {
        return 2;
    }

    return 3;
}

function fractional_bound_mixed(mixed $rest): int
{
    // @mago-expect analysis:mixed-operand
    if ($rest < 0.25) {
        return 1;
        // @mago-expect analysis:mixed-operand
    } elseif ($rest < 0.5) {
        return 2;
    }

    return 3;
}

function fractional_bound_match(float $rest): int
{
    return match (true) {
        $rest < 0.25 => 1,
        $rest < 0.5 => 2,
        default => 3,
    };
}

function fractional_bound_in_variable(float $rest): int
{
    $low = 0.25;
    $high = 0.5;

    if ($rest < $low) {
        return 1;
    } elseif ($rest < $high) {
        return 2;
    } elseif ($rest >= $high) {
        return 3;
    }

    return 4;
}

function fractional_bound_loop(): float
{
    $rest = 0;
    while ($rest < 0.75) {
        $rest += 0.2;
        if ($rest < 0.25) {
            continue;
        }

        if ($rest < 0.5) {
            continue;
        }
    }

    if ($rest < 0.85) {
        return 1.0;
    }

    return $rest;
}

function fractional_bound_removes_null(?float $price): float
{
    // @mago-expect analysis:possibly-null-operand
    if ($price >= 0.5) {
        return $price;
    }

    return 0.0;
}

/**
 * @param positive-int $limit
 */
function bound_of_nan(float $rest, int $limit): int
{
    if ($rest < $limit) {
        return 1;
    } elseif ($rest >= $limit) {
        return 2;
    }

    return 3;
}

function fractional_bound_of_int(int $rest): int
{
    if ($rest < 0.25) {
        return 1;
        // @mago-expect analysis:paradoxical-condition
    } elseif ($rest < 0.5) {
        return 2;
    }

    return 3;
}

function fractional_bound_of_nullable_int(?int $rest): int
{
    // @mago-expect analysis:possibly-null-operand
    if ($rest < 0.25) {
        return 1;
    }

    return $rest;
}

function fractional_bound_of_literal(bool $low): float
{
    $rest = $low ? 0.3 : 5;
    if ($rest >= 0.25) {
        return $rest;
    }

    return 0.0;
}
