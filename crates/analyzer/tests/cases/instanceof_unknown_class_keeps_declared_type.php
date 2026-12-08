<?php

declare(strict_types=1);

final class Known
{
}

/**
 * @mago-expect analysis:non-existent-class-like
 */
function declared(MissingA|int $value): MissingA|int
{
    // @mago-expect analysis:non-existent-class-like
    if ($value instanceof MissingA) {
        $copy = $value;

        return $copy;
    }

    return $value;
}

function known(Known $value): Known
{
    // @mago-expect analysis:non-existent-class-like
    if ($value instanceof MissingB) {
        return $value;
    }

    return $value;
}
