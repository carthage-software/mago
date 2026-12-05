<?php

declare(strict_types=1);

/**
 * @template-covariant T of int
 *
 * @mago-expect analysis:unused-template-parameter
 */
final class PossibleThisBox
{
    /** @psalm-assert-if-true PossibleThisBox<1> $this */
    public function isOne(): bool
    {
        return true;
    }

    /** @return PossibleThisBox<1>|null */
    public function one(): ?PossibleThisBox
    {
        if ($this->isOne()) {
            return $this;
        }

        return null;
    }
}

/**
 * @template-covariant T
 *
 * @mago-expect analysis:unused-template-parameter
 */
class ConflictingBox
{
    /** @psalm-assert-if-true ConflictingBox<string> $this */
    public function holdsString(): bool
    {
        return true;
    }
}

/**
 * @template T
 *
 * @extends ConflictingBox<T>
 */
final class ConflictingInvariantBox extends ConflictingBox
{
    /** @psalm-assert-if-true ConflictingInvariantBox<non-empty-string> $this */
    public function holdsNonEmptyString(): bool
    {
        return true;
    }
}

/** @param ConflictingBox<int> $box */
function conflicting_covariant_box(ConflictingBox $box): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if ($box->holdsString()) {
        return;
    }
}

/** @param ConflictingInvariantBox<int> $box */
function conflicting_subclass_box(ConflictingInvariantBox $box): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if ($box->holdsString()) {
        return;
    }
}

/** @param ConflictingInvariantBox<string> $box */
function conflicting_invariant_box(ConflictingInvariantBox $box): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if ($box->holdsNonEmptyString()) {
        return;
    }
}
