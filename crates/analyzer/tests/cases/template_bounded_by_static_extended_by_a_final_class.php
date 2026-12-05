<?php

declare(strict_types=1);

/** @template T of static */
abstract class SB
{
    /** @return T */
    abstract public function get(): object;
}

/** @extends SB<Child> */
final class Child extends SB
{
    public function get(): Child
    {
        return $this;
    }
}

/** @template T of static */
interface Gets
{
    /** @return T */
    public function get(): object;
}

/** @implements Gets<Impl> */
final class Impl implements Gets
{
    public function get(): Impl
    {
        return $this;
    }
}

final class Other
{
}

/** @extends SB<Other> */
// @mago-expect analysis:invalid-template-parameter
final class Sibling extends SB
{
    public function get(): Other
    {
        return new Other();
    }
}
