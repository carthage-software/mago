<?php

declare(strict_types=1);

/** @param list<string> $keys */
function rebound_in_a_loop(array $keys): int
{
    $a = 0;
    $x = &$a;
    unset($x);
    $z = 2;
    foreach ($keys as $_k) {
        $x = &$z;
    }

    // @mago-expect analysis:reference-reused-from-confusing-scope
    $x = 5;

    return $z + $a;
}

function reused_after_unset(): int
{
    $a = 0;
    $x = &$a;
    unset($x);
    $x = 5;

    return $x + $a;
}

function referenced_variable_unset(): int
{
    $a = 0;
    $x = &$a;
    unset($a);
    $x = 5;

    return $x;
}
