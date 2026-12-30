<?php

$x = $a
    // one
;

foo($x)
    /* one */
;

final class A
{
    public int $x = 1
        // one
    ;

    const B = 1
        /* one */
    ;
}

return $x
    // one
;
