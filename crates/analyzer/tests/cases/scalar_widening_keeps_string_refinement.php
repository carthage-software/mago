<?php

declare(strict_types=1);

/** @param numeric-string $value */
function takes_numeric(string $value): void
{
    echo $value;
}

/** @param numeric-string $numeric */
function pick(int $int, float $float, bool $bool, string $numeric): void
{
    $value = match (rand(0, 3)) {
        0 => $int,
        1 => $float,
        2 => $bool,
        default => $numeric,
    };

    if (is_string($value)) {
        takes_numeric($value);
    }
}
