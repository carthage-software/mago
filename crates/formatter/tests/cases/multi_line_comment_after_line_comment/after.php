<?php

bar(); /* one */
/* two
 */
$foo =
    $bar // one
    /* two
     * three */
    . baz();

foo(
    $a, // one
    /* two
     */ $b,
);
