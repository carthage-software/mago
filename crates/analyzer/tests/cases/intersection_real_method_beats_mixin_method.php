<?php

class MixedIn
{
    public function read(): string
    {
        return '';
    }
}

/** @mixin MixedIn */
interface Host
{
}

interface Real
{
    public function read(): int;
}

/** @param Real&Host $x */
function real_first($x): int
{
    return $x->read();
}

/** @param Host&Real $x */
function host_first($x): int
{
    return $x->read();
}
