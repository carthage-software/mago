<?php

declare(strict_types=1);

function fallback(): null
{
    return $never ?? null;
}

function last_seen(): void
{
    while (rand(0, 1)) {
        if (rand(0, 1)) {
            $last = 's';
            continue;
        }

        echo $last ?? 'none';
    }
}
