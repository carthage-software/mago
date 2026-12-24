<?php

namespace App;

use App\Solver\Grid; // the solver grid

// Lookup table for the solver.
// @mago-format-ignore-next
const GRID = [
    [1, 2, 3], [1, 2, ], [0, 0],
];

$a   =   1; // trailing comment

/** Rotation matrix. */

// @mago-format-ignore-start
const ROTATION = [
    [0,  1],
    [-1, 0],
];
// @mago-format-ignore-end

class Matrix
{
    // Keep this class in sync with the solver.

    /**
     * The identity matrix.
     */
    // @mago-format-ignore-next
    public const IDENTITY = [[1,0], [0,1]];

    public int $size   =   2; // rows

    /* The transposed matrix. */
    // @mago-format-ignore-next
    public const TRANSPOSED = [[0,1], [1,0]];

    /**
     * Multiplies two numbers.
     */
    // @mago-format-ignore-start
    public function multiply( $a , $b ) { return $a*$b; }
    // @mago-format-ignore-end

    public function add(int $a, int $b): int
    {
        # Fast path.
        // @mago-format-ignore-next
        if ($a===0) { return $b; }

        return $a   +   $b;
    }
}
