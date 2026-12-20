<?php

declare(strict_types=1);

/** @param positive-int $i */
function array_cast_of_never_is_never(int $i): void
{
    // @mago-expect analysis:redundant-condition-given-docblock-type,docblock-type-contradiction
    if ($i <= 0) {
        // @mago-expect analysis:impossible-assignment
        $as_array = (array) $i;
    }
}
