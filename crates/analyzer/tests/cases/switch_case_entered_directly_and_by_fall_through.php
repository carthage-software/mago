<?php

declare(strict_types=1);

function switch_fall_through_middle_case(string $s): string
{
    $x = null;
    switch ($s) {
        case 'a':
            $x = 1;
        case 'b':
            if ($x === null) {
                return 'b';
            }
        default:
            return 'd';
    }
}

/** @return 1|2|null */
function switch_fall_through_values(string $s): ?int
{
    $x = null;
    switch ($s) {
        case 'a':
            $x = 1;
        case 'b':
            $y = $x;
        case 'c':
            $x = 2;
            break;
        default:
            return null;
    }

    return $y ?? $x;
}
