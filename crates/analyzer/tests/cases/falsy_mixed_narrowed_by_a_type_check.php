<?php

declare(strict_types=1);

function falsy_mixed_bool(mixed $x): ?false
{
    if (!$x && is_bool($x)) {
        return $x;
    }

    return null;
}

/** @return 0|null */
function falsy_mixed_int(mixed $x): ?int
{
    if (!$x && is_int($x)) {
        return $x;
    }

    return null;
}
