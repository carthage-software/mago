<?php

declare(strict_types=1);

function do_break_or_condition(int $a): int
{
    do {
        if (rand(0, 1) === 1) {
            $a = 0;
            break;
        }

        ++$a;
    } while ($a < 10);

    if ($a >= 10) {
        return 1;
    }

    return $a;
}

/**
 * @return 2
 */
function do_break_only(): int
{
    $a = 1;
    do {
        $a = 2;
        break;
    } while (false);

    return $a;
}

/**
 * @return 2
 */
function do_infinite_with_break(): int
{
    $a = 1;
    do {
        $a = 2;
        if (rand(0, 1) === 1) {
            break;
        }

        $a = 3;
    } while (true);

    return $a;
}
