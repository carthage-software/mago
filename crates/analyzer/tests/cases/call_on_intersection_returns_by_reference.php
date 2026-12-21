<?php

declare(strict_types=1);

interface ReferenceReturnValue
{
    public function value(): int;
}

class ReferenceReturnHolder
{
    private int $value = 1;

    public function &value(): int
    {
        return $this->value;
    }
}

function &reference_return_from_intersection(ReferenceReturnHolder&ReferenceReturnValue $holder): int
{
    return $holder->value();
}
