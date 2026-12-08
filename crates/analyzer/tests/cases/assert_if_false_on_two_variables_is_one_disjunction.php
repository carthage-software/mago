<?php

declare(strict_types=1);

/**
 * @psalm-assert-if-false null $a
 * @psalm-assert-if-false null $b
 */
function any_set(?int $a, ?int $b): bool
{
    return $a !== null || $b !== null;
}

/**
 * @psalm-assert-if-false null $a
 */
function is_set(?int $a): bool
{
    return $a !== null;
}

function first(?int $a, ?int $b): int
{
    if (any_set($a, $b)) {
        // @mago-expect analysis:nullable-return-statement,invalid-return-statement
        return $a;
    }

    return 0;
}

function both_null(?int $a, ?int $b): null
{
    if (!any_set($a, $b)) {
        return $b;
    }

    return null;
}

function only(?int $a): int
{
    if (is_set($a)) {
        return $a;
    }

    return 0;
}
