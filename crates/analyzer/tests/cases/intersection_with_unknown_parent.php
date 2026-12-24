<?php

declare(strict_types=1);

interface IntersectionUnknownParentMarker {}

// @mago-expect analysis:non-existent-class-like
abstract class IntersectionUnknownParentChild extends IntersectionUnknownParentMissing {}

final class IntersectionUnknownParentKnown {}

function intersection_unknown_parent(IntersectionUnknownParentMarker&IntersectionUnknownParentChild $object): mixed
{
    $object->createMock();

    return $object->property;
}

trait IntersectionUnknownParentTrait
{
    public function run(): void
    {
        if (!$this instanceof IntersectionUnknownParentChild) {
            return;
        }

        $this->createMock();
    }
}

// @mago-expect analysis:non-existent-class-like
/**
 * @param IntersectionUnknownParentMarker&IntersectionUnknownParentAlsoMissing $object
 */
function intersection_unknown_member(object $object): void
{
    $object->createMock();
}

function intersection_known_parent(IntersectionUnknownParentMarker&IntersectionUnknownParentKnown $object): void
{
    // @mago-expect analysis:non-existent-method
    $object->createMock();
}
