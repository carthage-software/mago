<?php

declare(strict_types=1);

const BASE = 7;

final class Limits
{
    public const NEXT = BASE + 1;
    public const int TYPED = BASE + 1;
}

enum Level: int
{
    case Base = BASE;
}

/** @return 8 */
function next_limit(): int
{
    return Limits::NEXT;
}

/** @return 8 */
function typed_limit(): int
{
    return Limits::TYPED;
}

/** @return 7 */
function base_level(): int
{
    return Level::Base->value;
}
