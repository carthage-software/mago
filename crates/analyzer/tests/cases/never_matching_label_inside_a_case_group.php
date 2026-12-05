<?php

declare(strict_types=1);

/** @param 'a'|'b' $s */
function first_or_middle_label(string $s): void
{
    switch ($s) {
        // @mago-expect analysis:never-matching-switch-case
        case 'z':
        case 'a':
        // @mago-expect analysis:never-matching-switch-case
        case 'y':
        case 'b':
            echo $s;
            break;
    }
}

/** @param 'a'|'b' $s */
function last_label(string $s): void
{
    switch ($s) {
        case 'a':
        // @mago-expect analysis:never-matching-switch-case
        case 'z':
            echo $s;
            break;
    }
}
