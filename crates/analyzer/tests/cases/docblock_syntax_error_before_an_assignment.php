<?php

declare(strict_types=1);

final class Box
{
    public mixed $value = null;
}

function variable(): int
{
    /** @var array<string $number */ // @mago-expect analysis:invalid-docblock(1)
    $number = 1;

    return $number;
}

function property(Box $box): void
{
    /** @var array<string */ // @mago-expect analysis:invalid-docblock(1)
    $box->value = 1;
}

/** @param array<string, int> $map */
function item(array $map): int
{
    /** @var array<string $map['key'] */ // @mago-expect analysis:invalid-docblock(1)
    $map['key'] = 1;

    return $map['key'];
}
