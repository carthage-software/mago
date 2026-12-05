<?php

declare(strict_types=1);

/**
 * @template-covariant T of int
 *
 * @mago-expect analysis:unused-template-parameter
 */
final class NarrowedBox {}

/**
 * @param NarrowedBox<int> $box
 *
 * @psalm-assert NarrowedBox<1> $box
 */
function narrowed_box_assert_one(NarrowedBox $box): void {}

/**
 * @param NarrowedBox<int> $box
 *
 * @return NarrowedBox<1>
 */
function narrowed_box_after_assertion(NarrowedBox $box): NarrowedBox
{
    narrowed_box_assert_one($box);

    return $box;
}
