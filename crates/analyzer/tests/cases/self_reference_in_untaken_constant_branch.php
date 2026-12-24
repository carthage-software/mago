<?php

declare(strict_types=1);

final class Limits
{
    // @mago-expect analysis:redundant-condition
    public const A = true ? 1 : self::A;

    // @mago-expect analysis:impossible-condition
    public const B = false ? self::B : 2;

    // @mago-expect analysis:redundant-condition
    public const C = 1 ?: self::C;

    // @mago-expect analysis:redundant-null-coalesce
    public const D = 1 ?? self::D;

    // @mago-expect analysis:redundant-logical-operation
    public const E = false && self::E;

    // @mago-expect analysis:redundant-logical-operation
    public const F = 'yes' || self::F;
}

final class Loop
{
    // @mago-expect analysis:impossible-condition,unresolvable-class-constant
    public const A = false ? 1 : self::A;
}
