<?php

declare(strict_types=1);

/** @template-covariant T */
final class CovariantContainerBox
{
    /** @param T $value */
    public function __construct(
        public readonly mixed $value,
    ) {}
}

/** @template T */
final class InvariantContainerBox
{
    /** @param T $value */
    public function __construct(
        public mixed $value,
    ) {}
}

/**
 * @template T
 *
 * @param CovariantContainerBox<T> $box
 * @param T $value
 *
 * @return T
 */
function covariant_container_put(CovariantContainerBox $box, mixed $value): mixed
{
    return $value;
}

/**
 * @template T
 *
 * @param InvariantContainerBox<T> $box
 * @param T $value
 *
 * @return T
 */
function invariant_container_put(InvariantContainerBox $box, mixed $value): mixed
{
    return $value;
}

/** @param int|'a' $value */
function covariant_container_takes(int|string $value): void {}

/**
 * @param CovariantContainerBox<int> $covariant
 * @param InvariantContainerBox<int> $invariant
 */
function covariant_container_template_widens(
    CovariantContainerBox $covariant,
    InvariantContainerBox $invariant,
): void {
    covariant_container_takes(covariant_container_put($covariant, 'a'));
    invariant_container_put($invariant, 'a'); // @mago-expect analysis:invalid-argument
}
