<?php

declare(strict_types=1);

function on_string(string $s): int
{
    return match ($s) {
        'a' => 0,
        'b' => 1,
        // @mago-expect analysis:unreachable-match-arm
        'b' => 4,
        default => 5,
    };
}

function on_mixed(mixed $s): int
{
    return match ($s) {
        'a', 'b' => 0,
        // @mago-expect analysis:unreachable-match-arm
        "b", 'a' => 1,
        'b', 'c' => 2,
        default => 5,
    };
}
