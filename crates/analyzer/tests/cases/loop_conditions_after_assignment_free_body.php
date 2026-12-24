<?php

declare(strict_types=1);

final class Counter
{
    public int $count = 0;
}

function do_while(?Counter $counter): void
{
    do {
        if ($counter === null) {
            return;
        }
    } while ($counter->count < 5);
}

function for_post(?Counter $counter): void
{
    for (; ; print $counter->count) {
        if ($counter === null) {
            return;
        }
    }
}

function post_never_reached(?Counter $counter): void
{
    for (; ; print $counter->count) {
        return;
    }
}

function always_returns(): int
{
    do {
        return 1;
    } while (rand(0, 1) === 1);
}
