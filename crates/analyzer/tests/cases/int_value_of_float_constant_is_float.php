<?php

declare(strict_types=1);

final class FloatConstantValues
{
    public const float RATE = 1;
    public const ?float NULLABLE = 3;
    public const float NEGATIVE = -2;
    public const float|int EITHER = 1;
}

/** @param 1.0 $value */
function float_constant_takes_one(float $value): void
{
    echo $value;
}

/** @param 3.0 $value */
function float_constant_takes_three(float $value): void
{
    echo $value;
}

/** @param -2.0 $value */
function float_constant_takes_negative(float $value): void
{
    echo $value;
}

/** @param 1 $value */
function float_constant_takes_int(int $value): void
{
    echo $value;
}

float_constant_takes_one(FloatConstantValues::RATE);
float_constant_takes_three(FloatConstantValues::NULLABLE);
float_constant_takes_negative(FloatConstantValues::NEGATIVE);
float_constant_takes_int(FloatConstantValues::EITHER);
