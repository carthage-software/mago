<?php

declare(strict_types=1);

interface MayThrow
{
    public string $name {
        /** @throws \Exception */
        get;
    }
}

interface NeverThrows
{
    public string $name {
        /** @throws void */
        get;
    }
}

interface ThrowsRuntime
{
    public string $name {
        /** @throws \RuntimeException */
        get;
    }
}

final class MayThrowThenNever implements MayThrow, NeverThrows
{
    public string $name {
        get {
            throw new \Exception(); // @mago-expect analysis:unhandled-thrown-type
        }
    }
}

final class NeverThenMayThrow implements NeverThrows, MayThrow
{
    public string $name {
        get {
            throw new \Exception(); // @mago-expect analysis:unhandled-thrown-type
        }
    }
}

final class NarrowerWins implements MayThrow, ThrowsRuntime
{
    public string $name {
        get {
            throw new \RuntimeException();
        }
    }
}

final class WiderIsReported implements ThrowsRuntime, MayThrow
{
    public string $name {
        get {
            throw new \Exception(); // @mago-expect analysis:unhandled-thrown-type
        }
    }
}

final class OwnContractWins implements MayThrow, NeverThrows
{
    public string $name {
        /** @throws \LogicException */
        get {
            throw new \LogicException();
        }
    }
}

/** @throws void */
function reads_hook_that_never_throws(MayThrowThenNever $first, NeverThenMayThrow $second): string
{
    return $first->name . $second->name;
}

/** @throws \RuntimeException */
function reads_hook_with_narrower_contract(NarrowerWins $narrower): string
{
    return $narrower->name;
}

/** @throws void */
function reads_hook_that_throws(NarrowerWins $narrower): string
{
    return $narrower->name; // @mago-expect analysis:unhandled-thrown-type
}
