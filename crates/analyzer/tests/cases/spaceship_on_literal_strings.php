<?php

declare(strict_types=1);

/**
 * @param -1 $a
 * @param 1 $b
 * @param -1|0|1 $c
 */
function spaceship_takes(int $a, int $b, int $c): void
{
    echo $a + $b + $c;
}

function spaceship_calls(): void
{
    spaceship_takes(
        // @mago-expect analysis:redundant-type-comparison
        'a' <=> 'b',
        // @mago-expect analysis:redundant-type-comparison
        'b' <=> 'a',
        '10' <=> '9',
    );
}
