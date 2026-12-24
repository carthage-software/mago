<?php

declare(strict_types=1);

/**
 * @param 5 $a
 * @param -5 $b
 * @param 5.5 $c
 * @param -1000.0 $d
 */
function unary_takes(int $a, int $b, float $c, float $d): void
{
    echo $a + $b + $c + $d;
}

function unary_calls(): void
{
    unary_takes(+'5', -'5', +'5.5', -'1e3');
}
