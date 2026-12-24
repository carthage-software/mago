<?php

declare(strict_types=1);

/**
 * @param positive-int $p
 * @return non-falsy-string
 */
function positive_suffix(int $p, string $s): string
{
    return $p . $s;
}

/**
 * @param negative-int $n
 * @return non-falsy-string
 */
function negative_prefix(int $n, string $s): string
{
    return $s . $n;
}

/**
 * @param int<3, max> $i
 * @return non-falsy-string
 */
function ranged(int $i): string
{
    return '' . $i;
}

/** @return non-empty-string */
function any_int(int $i, string $s): string
{
    return $s . $i;
}

/** @return non-falsy-string */
function maybe_zero(int $i, string $s): string
{
    // @mago-expect analysis:invalid-return-statement
    return $i . $s;
}
