<?php

declare(strict_types=1);

/**
 * @throws Random\RandomException
 */
function nested_terminating_loop_check(): bool
{
    return random_int(0, 1) === 1;
}

function nested_terminating_loop_stop(int $value): never
{
    exit($value);
}

/**
 * @throws Random\RandomException
 */
function nested_terminating_for_loop(): int
{
    for ($i = 0; $i < 3; $i++) {
        if (nested_terminating_loop_check()) {
            $value = 1;
            continue;
        }

        for ($j = 0; $j < 3; $j++) {
            return 1;
        }
    }

    return $value;
}

/**
 * @throws Random\RandomException
 */
function nested_infinite_loop_without_break(): int
{
    for ($i = 0; $i < 3; $i++) {
        if (nested_terminating_loop_check()) {
            $value = 1;
            continue;
        }

        while (true) {
            if (nested_terminating_loop_check()) {
                return 1;
            }
        }
    }

    return $value;
}

/**
 * @throws Random\RandomException
 */
function nested_foreach_over_a_non_empty_array(): int
{
    for ($i = 0; $i < 3; $i++) {
        if (nested_terminating_loop_check()) {
            $value = 1;
            continue;
        }

        foreach ([1, 2] as $code) {
            nested_terminating_loop_stop($code);
        }
    }

    return $value;
}

/**
 * @throws Random\RandomException
 */
function nested_do_while_that_returns(): int
{
    for ($i = 0; $i < 3; $i++) {
        if (nested_terminating_loop_check()) {
            $value = 1;
            continue;
        }

        do {
            return 1;
        } while (nested_terminating_loop_check());
    }

    return $value;
}

/**
 * @param list<int> $codes
 *
 * @throws Random\RandomException
 */
function nested_foreach_that_may_not_run(array $codes): int
{
    for ($i = 0; $i < 3; $i++) {
        if (nested_terminating_loop_check()) {
            $value = 1;
            continue;
        }

        foreach ($codes as $_) {
            return 1;
        }
    }

    return $value; // @mago-expect analysis:possibly-undefined-variable
}
