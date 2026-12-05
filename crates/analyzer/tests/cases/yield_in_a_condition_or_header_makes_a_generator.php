<?php

declare(strict_types=1);

/** @return Generator<int, int, string, int> */
function yield_in_echo(): Generator
{
    echo yield 1;

    return 2;
}

/** @return Generator<int, int, string, int> */
function yield_in_if_condition(): Generator
{
    if (yield 1) {
        return 2;
    }

    return 3;
}

/** @return Generator<int, int, string, int> */
function yield_in_elseif_condition(bool $b): Generator
{
    if ($b) {
        return 1;
    } elseif (yield 2) {
        return 3;
    }

    return 4;
}

/** @return Generator<int, int, string, int> */
function yield_in_while_condition(): Generator
{
    while (yield 1) {
    }

    return 2;
}

/** @return Generator<int, int, string, int> */
function yield_in_foreach_header(): Generator
{
    foreach ((array) (yield 1) as $value) {
        echo $value;
    }

    return 2;
}

/** @return Generator<int, int, string, int> */
function yield_in_switch_case(int $x): Generator
{
    switch ($x) {
        case yield 1:
            return 2;
    }

    return 3;
}
