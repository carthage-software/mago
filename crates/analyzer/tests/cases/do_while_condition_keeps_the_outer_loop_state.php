<?php

declare(strict_types=1);

function condition_is_always_false(int $tries): void
{
    while ($tries > 0) {
        do {
            $tries--;
        } while (false);
    }
}

function outer_loop_always_runs(int $rest): int
{
    for ($i = 0; $i < 3; $i++) {
        $last = $i;
        do {
            $rest--;
        } while ($rest > 0);
    }

    return $last;
}

function outer_loop_may_not_run(int $tries): int
{
    while ($tries > 0) {
        do {
            $tries--;
        } while (($rest = $tries) > 5);
    }

    return $rest; // @mago-expect analysis:possibly-undefined-variable
}
