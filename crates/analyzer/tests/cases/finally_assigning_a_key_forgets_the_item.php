<?php

declare(strict_types=1);

/**
 * @return array<string, non-empty-list<int>>
 */
function finally_key_items(): array
{
    return ['b' => [1]];
}

function finally_key_assigned(string $k, string $j): void
{
    $a = finally_key_items();
    $a[$k] = [];

    try {
        echo 1;
    } finally {
        $k = $j;
    }

    if (($a[$k] ?? null) === [1]) {
        echo 2;
    }
}

function finally_key_possibly_assigned(string $k, string $j, bool $b): void
{
    $a = finally_key_items();
    $a[$k] = [];

    try {
        echo 1;
    } finally {
        if ($b) {
            $k = $j;
        }
    }

    if (($a[$k] ?? null) === [1]) {
        echo 2;
    }
}
