<?php

/**
 * @param mixed $x
 *
 * @psalm-assert-if-false string $x
 */
function rejects($x): bool
{
    return !is_string($x);
}

/** @param mixed $x */
function overwritten($x): bool
{
    if (!($x = rejects($x))) {
        return $x;
    }

    return true;
}
