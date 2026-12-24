<?php

declare(strict_types=1);

final class Limits
{
    public const FIVE = 5;
    public const NEGATIVE_FIVE = -self::FIVE;
    public const SIX = self::FIVE + 1;
    public const int TYPED_SIX = self::FIVE + 1;
    public const MAX = 9223372036854775807;
    public const NEGATIVE_MAX = -self::MAX;
    public const MIN = -9223372036854775807 - 1;
    public const ABS_MIN = -self::MIN;
}

const SHIFTED = -(1 << 63);

function negative_five(): int
{
    return Limits::NEGATIVE_FIVE;
}

function six(): int
{
    return Limits::SIX;
}

function typed_six(): int
{
    return Limits::TYPED_SIX;
}

function negative_max(): int
{
    return Limits::NEGATIVE_MAX;
}

function abs_min(): int
{
    return Limits::ABS_MIN; // @mago-expect analysis:invalid-return-statement
}

function shifted(): float
{
    return SHIFTED;
}
