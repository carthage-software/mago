<?php

declare(strict_types=1);

/** @param 'b' $value */
function only_b(string $value): string
{
    return $value;
}

/** @param 'a'|'b' $value */
function pick(string $value): int
{
    switch ($value) {
        case 'a':
            return 1;
        case only_b($value):
            return 2;
    }

    return 0;
}
