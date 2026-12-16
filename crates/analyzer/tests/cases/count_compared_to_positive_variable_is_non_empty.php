<?php

/**
 * @param list<int> $l
 * @param positive-int $p
 * @param int<0, max> $z
 *
 * @return non-empty-list<int>
 */
function equal(array $l, int $p, int $z): array
{
    if (count($l) === $p) {
        return $l;
    }

    if ($p <= count($l)) {
        return $l;
    }

    if (count($l) > $z) {
        return $l;
    }

    return [1];
}

/**
 * @param list<int> $l
 * @param int<0, max> $z
 *
 * @return non-empty-list<int>
 */
function may_be_zero(array $l, int $z): array
{
    if ($z === count($l)) {
        // @mago-expect analysis:invalid-return-statement
        return $l;
    }

    return [1];
}

/**
 * @param list<int> $l
 * @param positive-int $p
 * @param int<0, max> $z
 */
function guarded(array $l, int $p, int $z): void
{
    if ($p <= count($l)) {
        return;
    }

    if (count($l) > $z) {
        echo 1;
    }
}
