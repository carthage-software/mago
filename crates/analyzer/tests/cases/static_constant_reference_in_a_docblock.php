<?php

declare(strict_types=1);

class Base
{
    public const REF_A = 1;

    /**
     * @return static::REF_*
     */
    public function ret(): int
    {
        return static::REF_A;
    }

    /**
     * @param static::REF_* $value
     */
    public function take(int $value): void
    {
    }
}

final class Child extends Base
{
    public const REF_A = 5;
    public const REF_B = 2;
}

/**
 * @return 2|5
 */
function child(Child $child): int
{
    $child->take(2);

    return $child->ret();
}

function base(Base $base): void
{
    $base->take(1);
}
