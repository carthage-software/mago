<?php

declare(strict_types=1);

/** @return 1 */
function counter(): int
{
    $i = 0;
    [$i++ => $value] = [7];
    echo $value;

    return $i;
}
