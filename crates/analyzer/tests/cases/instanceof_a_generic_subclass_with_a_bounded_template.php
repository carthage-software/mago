<?php

declare(strict_types=1);

/** @template T of string */
class Par
{
    /** @var T|null */
    public $v = null;

    /** @param Par<'b'> $item */
    public function viaStatic(Par $item): void
    {
        if ($item instanceof static) {
            echo 1;
        }
    }
}

/**
 * @template U of string
 *
 * @extends Par<U>
 */
class Kid extends Par
{
}

/** @extends Par<'a'> */
final class OnlyA extends Par
{
}

/** @param Par<'b'> $item */
function generic_subclass(Par $item): void
{
    if ($item instanceof Kid) {
        echo 1;
    }
}

/** @param Par<'b'> $item */
function concrete_subclass(Par $item): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if ($item instanceof OnlyA) {
        echo 1;
    }
}
