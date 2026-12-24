<?php

function gen()
{
    $x = yield ($a or $b);
    $y = yield from ($a and $b);
    $z = yield $k => ($a xor $b);
    $w = yield ($a or $b) => $c;
    print ($a or $b);
    (print $a) or $b;
    yield $a || $b;
}
