<?php

declare(strict_types=1);

function closure_float_return_converts_int(): string
{
    $closure = fn(): float => 1;
    $result = $closure();

    if (is_float($result)) {
        return 'float';
    }

    return 'int';
}
