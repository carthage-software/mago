<?php

declare(strict_types=1);

class Open
{
    /**
     * @return ($other is static ? int : string)
     */
    public function check(object $other): int|string
    {
        return $other instanceof static ? 1 : 'x';
    }
}

final class Closed
{
    /**
     * @return ($other is static ? int : string)
     */
    public function check(object $other): int|string
    {
        return $other instanceof static ? 1 : 'x';
    }
}

function open(Open $a, Open $b): int|string
{
    return $a->check($b);
}

function open_as_int(Open $a, Open $b): int
{
    // @mago-expect analysis:invalid-return-statement
    return $a->check($b);
}

function closed(Closed $a, Closed $b): int
{
    return $a->check($b);
}
