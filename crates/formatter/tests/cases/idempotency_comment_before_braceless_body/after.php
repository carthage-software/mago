<?php

if ($a)
    // if
    echo 1;
elseif ($b)
    /* elseif */
    echo 2;
else
    // else
    echo 3;

foreach ($items as $item)
    // foreach
    echo $item;

while ($a)
    // while
    $a = false;

for ($i = 0; $i < 3; $i++)
    // for
    echo $i;

declare(ticks=1)
    // declare
    echo 1;

if ($a)
    // outer
    if ($b)
        // inner
        echo 1;
