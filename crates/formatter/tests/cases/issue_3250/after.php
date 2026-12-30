<?php

if ($a) {
    one();
// nothing to do here
} else {
    two();
}

if ($a) {
    one();

// first line
// second line
} elseif ($b) {
    two();
/* about the last branch */
} else if ($c) {
    three();

    // about three
// about the last branch
} else {
    four();

    // not in front of a branch
}

function f(): void
{
    if ($a) {
        one();
    /**
     * A docblock.
     */
    } else {
        two();
    }

    while ($a) {
        one();

        // not in front of a branch
    }

    elsewhere();

    if ($a) {
        // the only content of the branch
    } else {
        two();
    }

    if ($a) {
        one();

        // unindented code
    } else {
        two();
    }

    if ($a) {
        one(); // on the same line
    } else {
        two();
    }
}
