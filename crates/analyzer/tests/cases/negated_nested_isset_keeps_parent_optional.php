<?php

declare(strict_types=1);

/** @param array<string, array<string, string>> $map */
function lookup(array $map): int
{
    if (!isset($map['k']['n'])) {
        if (isset($map['k'])) {
            return 1;
        }

        return count($map);
    }

    return 0;
}
