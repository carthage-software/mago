<?php

declare(strict_types=1);

/** @template T */
final class IterableSplitBox
{
    /** @param T $value */
    public function __construct(
        public mixed $value,
    ) {}
}

/** @param IterableSplitBox<iterable<int>|object> $box */
function iterable_split_take_box(IterableSplitBox $box): void {}

/** @param array<int>|object $value */
function iterable_split_take_array_or_object(array|object $value): void {}

/** @param array<string>|object $value */
function iterable_split_take_strings_or_object(array|object $value): void {}

/**
 * @param IterableSplitBox<array<int>|object> $mutual
 * @param IterableSplitBox<array<int>> $proper
 * @param iterable<int> $ints
 */
function iterable_split_across_array_and_object(
    IterableSplitBox $mutual,
    IterableSplitBox $proper,
    iterable $ints,
): void {
    iterable_split_take_box($mutual);
    iterable_split_take_box($proper); // @mago-expect analysis:invalid-argument
    iterable_split_take_array_or_object($ints);
    iterable_split_take_strings_or_object($ints); // @mago-expect analysis:possibly-invalid-argument
}
