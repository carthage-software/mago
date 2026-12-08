<?php

declare(strict_types=1);

/** @return numeric-string */
function variable_on_right(string $value, int $number): string
{
    if ($number == $value) {
        return $value;
    }

    return '0';
}

/** @return numeric-string */
function literal_on_right(string $value): string
{
    if ($value == 5) {
        return $value;
    }

    return '0';
}

/** @return numeric-string */
function literal_on_left(string $value): string
{
    if (5 == $value) {
        return $value;
    }

    return '0';
}

/** @return numeric-string */
function float_literal(string $value): string
{
    if ($value == 1.5) {
        return $value;
    }

    return '0';
}

/** @return numeric-string */
function after_early_return(string $value): string
{
    if ($value != 5) {
        return '0';
    }

    return $value;
}

function else_branch_keeps_string(string $value): string
{
    if ($value == 5) {
        return '5';
    }

    return $value;
}
