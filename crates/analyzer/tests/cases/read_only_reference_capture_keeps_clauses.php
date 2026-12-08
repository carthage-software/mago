<?php

declare(strict_types=1);

final class Bag
{
    public function get(): int
    {
        return 1;
    }
}

function read_only(?Bag $bag): int
{
    $has = $bag !== null;
    $reader = function () use (&$bag): bool {
        return $bag !== null;
    };
    $reader();

    if ($has) {
        return $bag->get();
    }

    return 0;
}

function writer(?Bag $bag): int
{
    $has = $bag !== null;
    $writer = function () use (&$bag): void {
        $bag = null;
    };
    $writer();

    if ($has) {
        // @mago-expect analysis:possible-method-access-on-null
        return $bag->get();
    }

    return 0;
}
