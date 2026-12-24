<?php

class Matrix
{
    // Supported sizes.
    // @mago-format-ignore-start
    private const SIZES = [ 2,3 ];
    // @mago-format-ignore-end

    /** Sorted first. */
    // @mago-format-ignore-next
    public function add( $a , $b ) { return $a+$b; }

    /** Sorted second. */
    private function multiply(int $a, int $b): int
    {
        return $a * $b;
    }

    /** Sorted last. */
    private function negate(int $a): int
    {
        return -$a;
    }
}
