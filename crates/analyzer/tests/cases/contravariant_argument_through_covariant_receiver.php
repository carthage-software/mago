<?php

declare(strict_types=1);

class ProjectionEvent
{
}

class ProjectionOrderEvent extends ProjectionEvent
{
}

final class ProjectionOrderPlaced extends ProjectionOrderEvent
{
}

/**
 * @template TEvent of ProjectionEvent
 */
interface ProjectionListener
{
    /**
     * @param TEvent $event
     */
    public function handle(ProjectionEvent $event): void;
}

/**
 * @template TEvent of ProjectionEvent
 */
interface ProjectionSource
{
    /**
     * @param ProjectionListener<contravariant TEvent> $listener
     */
    public function subscribe(ProjectionListener $listener): void;
}

/**
 * @param ProjectionSource<covariant ProjectionOrderEvent> $orders
 * @param ProjectionListener<ProjectionOrderEvent> $audit
 * @param ProjectionListener<ProjectionOrderPlaced> $placed
 */
function projection_wire(ProjectionSource $orders, ProjectionListener $audit, ProjectionListener $placed): void
{
    $orders->subscribe($audit);
    // @mago-expect analysis:less-specific-argument
    $orders->subscribe($placed);
}
