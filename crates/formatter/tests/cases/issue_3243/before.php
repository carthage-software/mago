<?php

$b = strlen('a') // one
    // two
;

$b = strlen('a') # one
    # two
    # three
;

echo 1 // one
    // two
;

function f()
{
    global $a // one
        /* two */
    ;

    return 1
        // one
    ;
}

abstract class A
{
    const X = 1
        // one
    ;

    public $a
        // one
    ;

    abstract function b()
        // one
    ;

    use B
        // one
    ;

    public string $c {
        get
            // one
        ;
        set // one
            // two
        ;
    }
}
