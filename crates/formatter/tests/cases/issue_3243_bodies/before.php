<?php

function f()
{
    return $x // one
        // two
    ;
}

final class A
{
    public int $x = 1 # one
        # two
        # three
    ;
}

$a = 1 // one
    /* two */
;

if ($x) {
    foo(); // one
    // two
}

const B = 1 // one
    // two
?>
