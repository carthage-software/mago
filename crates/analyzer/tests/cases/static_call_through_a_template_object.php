<?php

declare(strict_types=1);

class Bag
{
    final public function __construct()
    {
    }

    public static function make(): static
    {
        return new static();
    }

    public static function plain(): self
    {
        return new self();
    }
}

abstract class Base extends Bag
{
}

/**
 * @template T of Base
 *
 * @param T $obj
 *
 * @return T
 */
function fill(Base $obj): Base
{
    return $obj::make();
}

/**
 * @template T of Base
 *
 * @param T $obj
 *
 * @return T
 */
function plain(Base $obj): Base
{
    // @mago-expect analysis:invalid-return-statement
    return $obj::plain();
}
