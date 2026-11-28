<?php

declare(strict_types=1);

interface StaticIntersectionMarker {}

final class StaticIntersectionFinal implements StaticIntersectionMarker
{
    /** @return StaticIntersectionMarker&static */
    public function get(): StaticIntersectionMarker
    {
        return $this;
    }

    /** @return static&StaticIntersectionMarker */
    public function getReversed(): StaticIntersectionMarker
    {
        return $this;
    }
}

class StaticIntersectionParent implements StaticIntersectionMarker
{
    /** @return StaticIntersectionMarker&static */
    public function tagged(): object
    {
        return $this;
    }
}

final class StaticIntersectionChild extends StaticIntersectionParent
{
    public function onlyChild(): int
    {
        return 1;
    }
}

function static_intersection_receiver(StaticIntersectionChild $child): int
{
    return $child->tagged()->onlyChild();
}
