<?php

declare(strict_types=1);

/** @param list<int> $list */
function continue_assignment_foreach(array $list): string
{
    foreach ($list as $item) {
        if ($item > 2) {
            $x = 'c';
            continue;
        }

        $x = 1;
    }

    return isset($x) && is_string($x) ? $x : '';
}

/** @param list<int> $list */
function continue_assignment_only(array $list): string
{
    foreach ($list as $item) {
        if ($item > 2) {
            $x = 'c';
            continue;
        }
    }

    return $x ?? '';
}

function continue_assignment_while(int $n): string
{
    while ($n > 0) {
        $n--;
        if ($n % 2 === 0) {
            $x = 'even';
            continue;
        }

        $x = 1;
    }

    return isset($x) && is_string($x) ? $x : '';
}

/** @param list<int> $list */
function continue_assignment_still_possibly_undefined(array $list): string
{
    foreach ($list as $item) {
        if ($item > 2) {
            $x = 'c';
            continue;
        }
    }

    return $x;
}
