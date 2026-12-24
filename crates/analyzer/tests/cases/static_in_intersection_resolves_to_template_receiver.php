<?php

declare(strict_types=1);

class StaticIntersectionBase {}

/**
 * @phpstan-require-extends StaticIntersectionBase
 */
interface StaticIntersectionPublishable
{
    public function label(): string;

    /**
     * @return StaticIntersectionBox<StaticIntersectionBase&static>
     */
    public static function scheduledQuery(): StaticIntersectionBox;
}

/**
 * @template T
 */
final class StaticIntersectionBox
{
    /**
     * @param list<T> $items
     */
    public function __construct(
        public array $items,
    ) {}
}

/**
 * @template TModel of StaticIntersectionBase&StaticIntersectionPublishable
 *
 * @param class-string<TModel> $template
 *
 * @return TModel|null
 */
function static_intersection_first(string $template): ?object
{
    return $template::scheduledQuery()->items[0] ?? null;
}
