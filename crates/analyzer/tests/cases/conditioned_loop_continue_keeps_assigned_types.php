<?php

declare(strict_types=1);

function for_continue_keeps_assignment(): int
{
    $value = 'start';
    for ($i = 0; $i < 3; $i++) {
        $value = $i;
        if (rand(0, 1)) {
            continue;
        }

        echo $value;
    }

    return $value;
}

function while_continue_keeps_assignment(): int
{
    $value = 'start';
    $i = 0;
    while ($i < 3) {
        $value = $i;
        $i++;
        if (rand(0, 1)) {
            continue;
        }

        echo $value;
    }

    return $value;
}

function do_while_continue_keeps_assignment(): int
{
    $value = 'start';
    $i = 0;
    do {
        $value = $i;
        $i++;
        if (rand(0, 1)) {
            continue;
        }

        echo $value;
    } while ($i < 10);

    return $value;
}

function continue_before_assignment_keeps_start(): int
{
    $value = 'start';
    for ($i = 0; $i < 3; $i++) {
        if (rand(0, 1)) {
            continue;
        }

        $value = $i;
    }

    /** @mago-expect analysis:invalid-return-statement */
    return $value;
}
