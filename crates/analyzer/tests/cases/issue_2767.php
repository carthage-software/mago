<?php

declare(strict_types=1);

/** @template T */
final class Opt
{
    /**
     * @template E
     * @param (Closure(): Opt<E>) $closure
     * @return Opt<T|E>
     */
    public function orElse(Closure $closure): Opt
    {
        return $this;
    }
}

/**
 * @param Opt<int> $o
 * @return Opt<int>
 */
function test(Opt $o): Opt
{
    return $o->orElse(static fn () => throw new \RuntimeException());
}

/**
 * @param Opt<int> $o
 * @return Opt<string>
 */
function control(Opt $o): Opt
{
    return $o->orElse(static fn () => throw new \RuntimeException());
}

/**
 * @param Opt<int> $o
 * @return Opt<int>
 */
function explicitNever(Opt $o): Opt
{
    return $o->orElse(static function (): never { throw new \RuntimeException(); });
}

/**
 * @param Opt<int> $o
 * @param Opt<string> $s
 * @return Opt<int>
 */
function inferenceWorks(Opt $o, Opt $s): Opt
{
    return $o->orElse(static fn (): Opt => $s);
}
