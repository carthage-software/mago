<?php

declare(strict_types=1);

function condition_increment_applies_once_finished(): bool
{
    return (bool) rand(0, 1);
}

/**
 * @param 0|1 $count
 */
function condition_increment_applies_once_probe(int $count): void
{
    echo $count;
}

function condition_increment_applies_once_loop(): void
{
    $count = 0;
    while (true) {
        if (condition_increment_applies_once_finished()) {
            if (++$count >= 2) {
                return;
            }
        } else {
            condition_increment_applies_once_probe($count);
            $count = 0;
        }
    }
}

/**
 * @return 1
 */
function condition_increment_applies_once_straight(): int
{
    $count = 0;
    // @mago-expect analysis:redundant-comparison
    // @mago-expect analysis:impossible-condition
    if (++$count >= 2) {
        return 1;
    }

    return $count;
}
