<?php

declare(strict_types=1);

function infinite_while_with_finally(): int {
    try {
        while (true) {
            $h = rand(0, 1);
            if ($h) {
                break;
            }
        }
    } finally {
        echo 1;
    }
    return $h;
}

function infinite_for_with_a_leaving_catch(): int {
    try {
        for (;;) {
            $h = rand(0, 1);
            if ($h) {
                break;
            }
        }
    } catch (Exception $e) {
        return 0;
    }
    return $h;
}

function do_while_with_finally(): int {
    try {
        do {
            $h = rand(0, 1);
        } while (!$h);
    } finally {
        echo 1;
    }
    return $h;
}

function while_that_may_not_run(): int
{
    try {
        while (rand(0, 1)) {
            $h = rand(0, 1);
        }
    } finally {
        echo 1;
    }

    // @mago-expect analysis:possibly-undefined-variable
    return $h;
}
