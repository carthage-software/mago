<?php

declare(strict_types=1);

/**
 * @template-covariant T of int
 *
 * @mago-expect analysis:unused-template-parameter
 */
abstract class IntersectedModel
{
    /** @psalm-assert-if-true self<1> $this */
    public function isOne(): bool
    {
        return true;
    }
}

/**
 * @template-covariant T of int
 *
 * @extends IntersectedModel<T>
 */
final class IntersectedUser extends IntersectedModel {}

/**
 * @param IntersectedUser<int> $user
 *
 * @return IntersectedModel<1>|null
 */
function intersected_user_as_one(IntersectedUser $user): ?IntersectedModel
{
    if ($user->isOne()) {
        return $user;
    }

    return null;
}

/**
 * @template T
 *
 * @mago-expect analysis:unused-template-parameter
 */
class IntersectedBox {}

/**
 * @template T
 *
 * @extends IntersectedBox<T>
 */
final class IntersectedSubBox extends IntersectedBox {}

/**
 * @param IntersectedBox<int> $box
 *
 * @psalm-assert-if-true IntersectedSubBox<string> $box
 */
function intersected_is_string_sub_box(IntersectedBox $box): bool
{
    return $box instanceof IntersectedSubBox;
}

/** @param IntersectedBox<int> $box */
function intersected_conflicting_sub_box(IntersectedBox $box): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if (intersected_is_string_sub_box($box)) {
        return;
    }
}

/**
 * @param IntersectedBox<int>|IntersectedSubBox<string> $box
 *
 * @psalm-assert-if-true IntersectedSubBox<string> $box
 */
function intersected_is_string_sub_box_of_union(IntersectedBox $box): bool
{
    return $box instanceof IntersectedSubBox;
}

/**
 * @param IntersectedBox<int>|IntersectedSubBox<string> $box
 *
 * @return IntersectedSubBox<string>|null
 */
function intersected_sub_box_from_union(IntersectedBox $box): ?IntersectedSubBox
{
    if (intersected_is_string_sub_box_of_union($box)) {
        return $box;
    }

    return null;
}
