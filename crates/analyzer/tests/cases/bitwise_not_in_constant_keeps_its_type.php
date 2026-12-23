<?php

declare(strict_types=1);

final class BitwiseNotInConstant
{
    public const FLOAT = ~4.0;

    public const STRING = ~'ab';
}

/**
 * @return -5
 */
function bitwise_not_of_float_constant(): int
{
    return BitwiseNotInConstant::FLOAT;
}

function bitwise_not_of_string_constant(): string
{
    return BitwiseNotInConstant::STRING;
}
