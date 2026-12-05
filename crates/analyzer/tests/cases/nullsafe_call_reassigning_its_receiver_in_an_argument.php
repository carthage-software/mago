<?php

declare(strict_types=1);

final class Box
{
    public function foo(mixed $_x): self
    {
        return $this;
    }
}

function takes_int_or_null(null|int $_x): void
{
}

function reassigned(null|Box $h): void
{
    $h?->foo($h = 1);
    takes_int_or_null($h);
}

function reassigned_to_null(null|Box $h): void
{
    $h?->foo($h = null);
    takes_int_or_null($h);
}
