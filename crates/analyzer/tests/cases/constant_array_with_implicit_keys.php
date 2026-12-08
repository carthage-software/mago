<?php

declare(strict_types=1);

final class Keys
{
    public const NEGATIVE = [-42 => 'x', 'y'];
    public const MIXED = ['k' => 1, 2];
    public const GAPS = ['a', 5 => 'b', 'c'];
}

/** @return 'y' */
function after_negative(): string
{
    return Keys::NEGATIVE[-41];
}

/** @return 2 */
function after_string_key(): int
{
    return Keys::MIXED[0];
}

/** @return 'c' */
function after_gap(): string
{
    return Keys::GAPS[6];
}
