<?php

declare(strict_types=1);

/**
 * @return int<1, 10>
 */
function legacy(): int
{
    return rand(10, 1);
}

function equal_bounds(): void
{
    $value = mt_rand(5, 5);
    // @mago-expect analysis:redundant-comparison,redundant-condition
    if ($value === 5) {
        echo 'always';
    }
}

/**
 * @throws Random\RandomException
 */
function throwing(): int
{
    return random_int(10, 1) + mt_rand(10, 1);
}
