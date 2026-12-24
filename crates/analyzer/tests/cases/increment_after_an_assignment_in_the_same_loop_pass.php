<?php

declare(strict_types=1);

/** @param 2 $n */
function increment_same_pass_takes_two(int $n): void
{
    echo $n;
}

/** @param list<string> $list */
function increment_same_pass(array $list): void
{
    foreach ($list as $_) {
        $i = 0;
        $i++;
        $i++;
        increment_same_pass_takes_two($i);

        $j = 3;
        $j--;
        increment_same_pass_takes_two($j);
    }
}

/** @param list<string> $list */
function increment_across_passes(array $list): bool
{
    $i = 0;
    foreach ($list as $_) {
        $i++;
    }

    return $i === 5;
}
