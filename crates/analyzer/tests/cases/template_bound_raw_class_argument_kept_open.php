<?php

declare(strict_types=1);

/**
 * @template T of RawBoundThing
 */
abstract class RawBoundThing
{
    /** @var T|null */
    public mixed $other = null;
}

/**
 * @extends RawBoundThing<RawBoundThingOne>
 */
final class RawBoundThingOne extends RawBoundThing
{
}

/**
 * @template X of RawBoundThing
 */
abstract class RawBoundHolder
{
    /** @var X|null */
    public mixed $held = null;
}

/**
 * @extends RawBoundHolder<RawBoundThing<RawBoundThingOne>>
 */
final class RawBoundThingHolder extends RawBoundHolder
{
}
