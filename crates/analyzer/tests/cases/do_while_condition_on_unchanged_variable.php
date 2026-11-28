<?php

declare(strict_types=1);

function do_while_unchanged_int(int $i): int
{
    do {
        echo 'a';
    } while ($i > 5);

    return $i;
}

/** @return int<min, 5> */
function do_while_unchanged_int_range(int $i): int
{
    do {
        echo 'a';
    } while ($i > 5);

    return $i;
}

function do_while_unchanged_nullable(?int $a): int
{
    do {
        echo 'c';
    } while ($a === null);

    return $a;
}

function do_while_counter(): int
{
    $i = 0;
    do {
        $i++;
    } while ($i < 5);

    return $i;
}
