<?php

declare(strict_types=1);

final class RawParentValue {}

/**
 * @template O = string
 */
interface RawParentPipe
{
    /** @return O */
    public function out(): mixed;
}

/**
 * @extends RawParentPipe<RawParentValue>
 */
interface RawParentBoundPipe extends RawParentPipe {}

interface RawParentDeepPipe extends RawParentBoundPipe {}

/**
 * @template T of object
 *
 * @extends RawParentPipe<T>
 */
interface RawParentGenericPipe extends RawParentPipe {}

/**
 * @implements RawParentPipe<RawParentValue>
 */
abstract class RawParentWritten implements RawParentPipe {}

abstract class RawParentChildFirst implements RawParentBoundPipe, RawParentPipe {}

abstract class RawParentParentFirst implements RawParentPipe, RawParentBoundPipe {}

abstract class RawParentInherited extends RawParentWritten implements RawParentPipe {}

abstract class RawParentDeep implements RawParentPipe, RawParentDeepPipe {}

/**
 * @implements RawParentGenericPipe<RawParentValue>
 */
abstract class RawParentGeneric implements RawParentPipe, RawParentGenericPipe {}

interface RawParentSubInterface extends RawParentPipe, RawParentBoundPipe {}

enum RawParentCase implements RawParentPipe, RawParentBoundPipe
{
    case A;

    #[Override]
    public function out(): RawParentValue
    {
        return new RawParentValue();
    }
}

/**
 * @implements RawParentPipe<int>
 */
// @mago-expect analysis:invalid-template-parameter
abstract class RawParentConflict implements RawParentPipe, RawParentBoundPipe {}

abstract class RawParentAlone implements RawParentPipe {}

/** @return list<RawParentValue> */
function raw_parent_values(
    RawParentChildFirst $a,
    RawParentParentFirst $b,
    RawParentInherited $c,
    RawParentDeep $d,
    RawParentGeneric $e,
    RawParentSubInterface $f,
): array {
    return [$a->out(), $b->out(), $c->out(), $d->out(), $e->out(), $f->out()];
}

function raw_parent_default(RawParentAlone $alone): string
{
    return $alone->out();
}
