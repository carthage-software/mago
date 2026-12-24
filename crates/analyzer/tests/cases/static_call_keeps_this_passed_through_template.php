<?php

declare(strict_types=1);

class StaticCallKeepsThis
{
    final public function __construct() {}

    /**
     * @template T
     *
     * @param T $value
     *
     * @return array{T, static}
     */
    public static function pair(mixed $value): array
    {
        return [$value, new static()];
    }

    public function givenInAPair(): static
    {
        return StaticCallKeepsThis::pair($this)[0];
    }

    public static function made(): static
    {
        // @mago-expect analysis:less-specific-return-statement
        return StaticCallKeepsThis::pair(1)[1];
    }
}
